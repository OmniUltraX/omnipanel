//! Bounded capture of fixture PTY output for an approved `omni_terminal_exec`.
//!
//! The official orchestrator expects `ToolExecutor::execute` to return the
//! **actual** tool result. Round 6 returned a labeled stub after writing the
//! PTY; that stub must not be described as a command transcript, and the
//! success path here refuses to invent another one.
//!
//! Success is reported only when this session's OSC 133 `D;<ec>` is observed
//! for the armed capture. Cancel, disconnect, timeout, and tab-close are
//! failures, never a fake success, and never write a different tab.
//!
//! Captured bytes stay inside this process and the local HTTP fixture
//! loopback. They are not sent to an external model.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use tokio::sync::Notify;

use crate::shell_run::Osc133;
use crate::table::CancelToken;
use crate::task::RequestId;

/// Hard cap so a runaway command cannot grow capture memory without bound.
pub const PTY_CAPTURE_MAX_BYTES: usize = 32 * 1024;
pub const PTY_CAPTURE_DEFAULT_TIMEOUT: Duration = Duration::from_secs(20);

pub const TOOL_RESULT_HEADER: &str = "fixture PTY 输出（本地夹具，不是真实模型，不是 stub）";

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CaptureOutcome {
    Finished {
        session_id: String,
        request_id: RequestId,
        command: String,
        output: String,
        exit_code: i32,
        truncated: bool,
    },
    Cancelled {
        session_id: String,
        request_id: RequestId,
    },
    Disconnected {
        session_id: String,
        request_id: RequestId,
    },
    TimedOut {
        session_id: String,
        request_id: RequestId,
    },
    TabClosed {
        session_id: String,
        request_id: RequestId,
    },
    Refused {
        session_id: String,
        request_id: RequestId,
        message: String,
    },
}

impl CaptureOutcome {
    pub fn is_success(&self) -> bool {
        matches!(self, Self::Finished { .. })
    }

    pub fn session_id(&self) -> &str {
        match self {
            Self::Finished { session_id, .. }
            | Self::Cancelled { session_id, .. }
            | Self::Disconnected { session_id, .. }
            | Self::TimedOut { session_id, .. }
            | Self::TabClosed { session_id, .. }
            | Self::Refused { session_id, .. } => session_id,
        }
    }

    /// Format returned to official `run_turn` as the tool_result content.
    pub fn tool_result(&self) -> String {
        match self {
            Self::Finished {
                output,
                exit_code,
                truncated,
                command,
                session_id,
                ..
            } => {
                let cut = if *truncated {
                    format!("\n[输出已截断，上限 {PTY_CAPTURE_MAX_BYTES} 字节]")
                } else {
                    String::new()
                };
                format!(
                    "{TOOL_RESULT_HEADER}\nsession: {session_id}\ncommand: {command}\nexit_code: {exit_code}\n--- output ---\n{output}{cut}"
                )
            }
            Self::Cancelled { session_id, .. } => {
                format!(
                    "已取消，未把该次执行记为成功（{TOOL_RESULT_HEADER}，session {session_id}）"
                )
            }
            Self::Disconnected { session_id, .. } => {
                format!(
                    "会话断开，未把该次执行记为成功（{TOOL_RESULT_HEADER}，session {session_id}）"
                )
            }
            Self::TimedOut { session_id, .. } => {
                format!(
                    "等待 OSC 133 命令结束超时，未把该次执行记为成功（{TOOL_RESULT_HEADER}，session {session_id}）"
                )
            }
            Self::TabClosed { session_id, .. } => {
                format!(
                    "标签已关闭，未把该次执行记为成功（{TOOL_RESULT_HEADER}，session {session_id}）"
                )
            }
            Self::Refused { message, .. } => message.clone(),
        }
    }
}

struct LiveCapture {
    request_id: RequestId,
    command: String,
    raw: Vec<u8>,
    capturing: bool,
    truncated: bool,
    outcome: Option<CaptureOutcome>,
    notify: Arc<Notify>,
}

#[derive(Clone, Default)]
pub struct PtyExecBridge {
    inner: Arc<Mutex<HashMap<String, LiveCapture>>>,
}

impl PtyExecBridge {
    pub fn new() -> Self {
        Self::default()
    }

    /// Arm capture for the named fixture session *before* writing the command.
    /// Idempotent for the same session + request.
    pub fn ensure_started(
        &self,
        session_id: impl Into<String>,
        request_id: RequestId,
        command: impl Into<String>,
    ) {
        let session_id = session_id.into();
        let command = command.into();
        let mut map = self.inner.lock().expect("pty capture");
        if let Some(existing) = map.get(&session_id) {
            if existing.request_id == request_id && existing.outcome.is_none() {
                return;
            }
            if let Some(prev) = map.remove(&session_id) {
                if prev.outcome.is_none() {
                    let outcome = CaptureOutcome::Cancelled {
                        session_id: session_id.clone(),
                        request_id: prev.request_id,
                    };
                    // drop previous waiter without faking success
                    prev.notify.notify_waiters();
                    let _ = outcome;
                }
            }
        }
        map.insert(
            session_id,
            LiveCapture {
                request_id,
                command,
                raw: Vec::new(),
                capturing: false,
                truncated: false,
                outcome: None,
                notify: Arc::new(Notify::new()),
            },
        );
    }

    /// Observe the UI-owned capture without rearming it. It may have completed
    /// before the approval waiter wakes; only the owner of a new write may arm.
    pub fn has_capture_for(&self, session_id: &str, request_id: RequestId, command: &str) -> bool {
        self.inner.lock().expect("pty capture").get(session_id)
            .is_some_and(|c| c.request_id == request_id && c.command == command)
    }

    pub fn on_pty_bytes(&self, session_id: &str, bytes: &[u8], marks: &[Osc133]) {
        let mut map = self.inner.lock().expect("pty capture");
        let Some(cap) = map.get_mut(session_id) else {
            return;
        };
        if cap.outcome.is_some() {
            return;
        }
        let starting = marks.iter().any(|m| matches!(m, Osc133::CommandStart));
        if starting && !cap.capturing {
            cap.capturing = true;
            cap.raw.clear();
        }
        // Append this chunk before handling D, so output that arrives in the
        // same read as CommandEnd is not dropped.
        if cap.capturing && !bytes.is_empty() && cap.outcome.is_none() {
            let room = PTY_CAPTURE_MAX_BYTES.saturating_sub(cap.raw.len());
            if room == 0 {
                cap.truncated = true;
            } else if bytes.len() > room {
                cap.raw.extend_from_slice(&bytes[..room]);
                cap.truncated = true;
            } else {
                cap.raw.extend_from_slice(bytes);
            }
        }
        for mark in marks {
            if let Osc133::CommandEnd { exit } = *mark {
                if cap.capturing && cap.outcome.is_none() {
                    let output = strip_controls(&cap.raw);
                    let exit_code = exit.unwrap_or(-1);
                    cap.outcome = Some(CaptureOutcome::Finished {
                        session_id: session_id.to_string(),
                        request_id: cap.request_id,
                        command: cap.command.clone(),
                        output,
                        exit_code,
                        truncated: cap.truncated,
                    });
                    cap.notify.notify_waiters();
                    return;
                }
            }
        }
    }

    pub fn abort(&self, session_id: &str, expected: Option<RequestId>, outcome: CaptureOutcome) {
        let mut map = self.inner.lock().expect("pty capture");
        let Some(cap) = map.get_mut(session_id) else {
            return;
        };
        if let Some(id) = expected {
            if cap.request_id != id {
                return;
            }
        }
        if cap.outcome.is_none() {
            cap.outcome = Some(outcome);
            cap.notify.notify_waiters();
        }
    }

    pub fn abort_session(&self, session_id: &str, outcome: CaptureOutcome) {
        self.abort(session_id, None, outcome);
    }

    pub fn is_armed(&self, session_id: &str) -> bool {
        self.inner
            .lock()
            .expect("pty capture")
            .get(session_id)
            .is_some_and(|c| c.outcome.is_none())
    }

    /// Read-only UI projection of the same completed capture sent to the tool.
    /// Session and request must both match; never borrow another tab's result.
    pub fn completed(&self, session_id: &str, request_id: RequestId) -> Option<CaptureOutcome> {
        self.snapshot(session_id, request_id)?.0
    }

    fn snapshot(
        &self,
        session_id: &str,
        request_id: RequestId,
    ) -> Option<(Option<CaptureOutcome>, Arc<Notify>)> {
        let map = self.inner.lock().expect("pty capture");
        let cap = map.get(session_id)?;
        if cap.request_id != request_id {
            return None;
        }
        Some((cap.outcome.clone(), cap.notify.clone()))
    }

    /// Wait until this capture gets a real `D;<ec>`, or a failure outcome.
    /// Never invents a successful transcript.
    pub async fn wait(
        &self,
        session_id: &str,
        request_id: RequestId,
        cancel: &CancelToken,
        timeout: Duration,
    ) -> CaptureOutcome {
        let deadline = tokio::time::Instant::now() + timeout;
        loop {
            if cancel.is_cancelled() {
                let outcome = CaptureOutcome::Cancelled {
                    session_id: session_id.to_string(),
                    request_id,
                };
                self.abort(session_id, Some(request_id), outcome.clone());
                return outcome;
            }
            let Some((outcome, notify)) = self.snapshot(session_id, request_id) else {
                return CaptureOutcome::Refused {
                    session_id: session_id.to_string(),
                    request_id,
                    message: format!(
                        "没有为当前夹具会话装备 PTY 捕获，拒绝编造成功 stub（session {session_id}）"
                    ),
                };
            };
            if let Some(done) = outcome {
                return done;
            }
            let left = deadline.saturating_duration_since(tokio::time::Instant::now());
            if left.is_zero() {
                let outcome = CaptureOutcome::TimedOut {
                    session_id: session_id.to_string(),
                    request_id,
                };
                self.abort(session_id, Some(request_id), outcome.clone());
                return outcome;
            }
            tokio::select! {
                _ = notify.notified() => {}
                _ = tokio::time::sleep(left) => {}
            }
        }
    }
}

/// Drop OSC / CSI / C0 besides tab and newline so the tool_result is readable.
pub fn strip_controls(bytes: &[u8]) -> String {
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        let b = bytes[i];
        if b == 0x1b {
            if i + 1 < bytes.len() && bytes[i + 1] == b']' {
                let rest = &bytes[i + 2..];
                let bel = rest.iter().position(|&c| c == 0x07);
                let st = rest.windows(2).position(|w| w == [0x1b, b'\\']);
                let end = match (bel, st) {
                    (Some(a), Some(b)) if a <= b => Some((a, 1)),
                    (Some(a), None) => Some((a, 1)),
                    (None, Some(b)) => Some((b, 2)),
                    _ => None,
                };
                if let Some((rel, term)) = end {
                    i += 2 + rel + term;
                    continue;
                }
                break;
            }
            if i + 1 < bytes.len()
                && (bytes[i + 1] == b'[' || bytes[i + 1] == b'(' || bytes[i + 1] == b')')
            {
                i += 2;
                while i < bytes.len() {
                    let c = bytes[i];
                    i += 1;
                    if (b'@'..=b'~').contains(&c) {
                        break;
                    }
                }
                continue;
            }
            i += 1;
            continue;
        }
        if b == b'\r' {
            if i + 1 < bytes.len() && bytes[i + 1] == b'\n' {
                i += 1;
                continue;
            }
            out.push(b'\n');
            i += 1;
            continue;
        }
        if b == b'\n' || b == b'\t' || (b >= 0x20 && b != 0x7f) {
            out.push(b);
        }
        i += 1;
    }
    String::from_utf8_lossy(&out).trim().to_string()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::task::TaskKind;
    use crate::DeliveryGate;

    #[tokio::test]
    async fn finishes_on_osc_d_with_bounded_stripped_output() {
        let bridge = PtyExecBridge::new();
        let id = DeliveryGate::new().begin("tab-a", TaskKind::AiStream).id;
        bridge.ensure_started("tab-a", id, "echo MOCK-ROUND6");
        bridge.on_pty_bytes("tab-a", b"\x1b]133;C\x07", &[Osc133::CommandStart]);
        bridge.on_pty_bytes(
            "tab-a",
            b"\x1b[?2004l\rMOCK-ROUND6\r\n\x1b]133;D;0\x07",
            &[Osc133::CommandEnd { exit: Some(0) }],
        );
        let out = bridge
            .wait("tab-a", id, &CancelToken::new(), Duration::from_secs(1))
            .await;
        match out {
            CaptureOutcome::Finished {
                output,
                exit_code,
                truncated,
                ..
            } => {
                assert_eq!(exit_code, 0);
                assert!(!truncated);
                assert_eq!(output, "MOCK-ROUND6");
                let text = CaptureOutcome::Finished {
                    session_id: "tab-a".into(),
                    request_id: id,
                    command: "echo MOCK-ROUND6".into(),
                    output,
                    exit_code,
                    truncated,
                }
                .tool_result();
                assert!(text.contains(TOOL_RESULT_HEADER));
                assert!(text.contains("exit_code: 0"));
                assert!(text.contains("MOCK-ROUND6"));
                assert!(!text.contains("命令已批准写入"));
            }
            other => panic!("{other:?}"),
        }
    }

    #[tokio::test]
    async fn cancel_is_not_success() {
        let bridge = PtyExecBridge::new();
        let id = DeliveryGate::new().begin("tab-a", TaskKind::AiStream).id;
        bridge.ensure_started("tab-a", id, "sleep 5");
        let cancel = CancelToken::new();
        cancel.cancel();
        let out = bridge
            .wait("tab-a", id, &cancel, Duration::from_secs(1))
            .await;
        assert!(!out.is_success());
        assert!(out.tool_result().contains("已取消"));
    }

    #[tokio::test]
    async fn other_session_bytes_do_not_complete_capture() {
        let bridge = PtyExecBridge::new();
        let id = DeliveryGate::new().begin("tab-a", TaskKind::AiStream).id;
        bridge.ensure_started("tab-a", id, "echo A");
        bridge.on_pty_bytes(
            "tab-b",
            b"\x1b]133;C\x07hi\x1b]133;D;0\x07",
            &[Osc133::CommandStart, Osc133::CommandEnd { exit: Some(0) }],
        );
        assert!(bridge.is_armed("tab-a"));
        let out = tokio::time::timeout(
            Duration::from_millis(80),
            bridge.wait("tab-a", id, &CancelToken::new(), Duration::from_millis(50)),
        )
        .await
        .expect("timeout path");
        assert!(matches!(out, CaptureOutcome::TimedOut { .. }));
        assert!(!out.is_success());
    }
}

#[cfg(test)]
mod rearm_protocol_regression {
    use super::*;
    #[test]
    fn explicit_new_write_same_command_rearms_but_d_without_c_still_cannot_finish() {
        let b=PtyExecBridge::new();let r=RequestId(811);
        b.ensure_started("tab",r,"same command");
        b.on_pty_bytes("tab",b"old-output",&[Osc133::CommandStart,Osc133::CommandEnd{exit:Some(0)}]);
        assert!(b.has_capture_for("tab",r,"same command"));
        assert!(!b.has_capture_for("tab",r,"different command"));
        assert!(b.completed("tab",r).is_some());
        b.ensure_started("tab",r,"same command"); // Explicit next approved write.
        assert!(b.completed("tab",r).is_none());
        b.on_pty_bytes("tab",b"not-executed-echo",&[Osc133::CommandEnd{exit:Some(0)}]);
        assert!(b.completed("tab",r).is_none(),"D or echo alone is never execution capture");
        b.on_pty_bytes("tab",b"new-output",&[Osc133::CommandStart,Osc133::CommandEnd{exit:Some(0)}]);
        let text=b.completed("tab",r).unwrap().tool_result();
        assert!(text.contains("new-output") && !text.contains("old-output") && !text.contains("not-executed-echo"));
    }
}
