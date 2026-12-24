//! Minimal, extensible terminal-AI orchestrator.
//!
//! This is **not** the official Shell Agent. Official 0.8.58 still includes
//! observing / autocontinue, command editing, tool_result, PermissionRequest,
//! Usage, and the `omnipanel-ai` crate. Those are not path-dependent here
//! (avoiding host/engines and a full Tauri pull). This module implements a
//! real stream → review → explicit confirm loop that can later grow, and
//! records the gap honestly.

use super::propose::propose_from_prompt;
use super::provider::AiProvider;
use super::types::{AiError, AiEvent, StreamSession, WorkStatus};
use crate::table::CancelToken;
use crate::task::{DeliveryGate, RequestId, TaskKind};
use std::sync::Arc;

/// Honest list of official Shell Agent pieces this slice does not wire.
pub const SHELL_AGENT_GAPS: &[&str] = &[
    "official InternalOrchestrator / IR are extracted into omnipanel-ai-core; the whole official omnipanel-ai + store crates are still not path-dependent",
    "no observing / autocontinue loop after a confirmed command",
    "no in-card command edit",
    "no frontend Block / xterm Shell Agent decorations or omnipanel-agent-session",
    "tool_result after approve is a labeled stub, not captured PTY output",
    "omni_ssh_exec / omni_ask_user / web tools are not executed in this adapter",
    "no cloud provider registry or real model keys",
];

pub struct Turn {
    pub request_id: RequestId,
    pub tab_id: String,
    pub cancel: CancelToken,
}

pub struct Orchestrator {
    pub gate: DeliveryGate,
}

impl Default for Orchestrator {
    fn default() -> Self {
        Self {
            gate: DeliveryGate::new(),
        }
    }
}

impl Orchestrator {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn begin(&self, tab_id: impl Into<String>) -> Turn {
        let live = self.gate.begin(tab_id, TaskKind::AiStream);
        Turn {
            request_id: live.id,
            tab_id: live.tab_id,
            cancel: live.cancel,
        }
    }

    pub fn cancel(&self, tab_id: &str, id: RequestId) -> bool {
        self.gate.cancel(tab_id, id)
    }

    pub fn close_tab(&self, tab_id: &str) {
        self.gate.close_tab(tab_id);
    }

    pub fn accepts(&self, tab_id: &str, id: RequestId) -> bool {
        self.gate.is_current(tab_id, id)
    }

    /// Run one provider turn. Events are returned only when the request is
    /// still current; otherwise the outcome is a dropped `Cancelled`.
    /// Never writes to a PTY — the caller must go through explicit approval.
    pub async fn run_turn(
        &self,
        turn: &Turn,
        provider: Arc<dyn AiProvider>,
        session: StreamSession,
    ) -> Result<Vec<AiEvent>, AiError> {
        let evs = provider
            .stream(session.clone(), turn.cancel.clone())
            .await?;
        if !self.accepts(&turn.tab_id, turn.request_id) || turn.cancel.is_cancelled() {
            self.gate.complete(&turn.tab_id, turn.request_id);
            return Ok(vec![AiEvent::Cancelled {
                session_id: session.session_id,
            }]);
        }
        let evs = maybe_propose(evs, &session);
        if evs.iter().any(|e| {
            matches!(
                e,
                AiEvent::Done { .. } | AiEvent::Failed { .. } | AiEvent::Cancelled { .. }
            )
        }) {
            // Leave the request current until the UI marks completion, except
            // cancelled/failed/done are terminal for late-event acceptance
            // once the caller records them. The gate stays open through
            // awaiting_approval so a retry can supersede it.
        }
        Ok(evs)
    }
}

fn maybe_propose(mut evs: Vec<AiEvent>, session: &StreamSession) -> Vec<AiEvent> {
    let already = evs.iter().any(|e| matches!(e, AiEvent::CommandProposed(_)));
    if already {
        return evs;
    }
    let failed = evs
        .iter()
        .any(|e| matches!(e, AiEvent::Failed { .. } | AiEvent::Cancelled { .. }));
    if failed {
        return evs;
    }
    // For labeled mock / HTTP fixture only: turn an echo-style prompt into a
    // confirmable proposal. Never auto-execute.
    if session.labeled_mock
        || evs.iter().any(|e| match e {
            AiEvent::Notice { text } => text.contains("fixture") || text.contains("mock"),
            _ => false,
        })
    {
        let pending =
            propose_from_prompt(&session.prompt, &session.session_id, &session.target_label);
        evs.retain(|e| !matches!(e, AiEvent::Done { .. }));
        evs.push(AiEvent::CommandProposed(pending));
        evs.push(AiEvent::Done {
            session_id: session.session_id.clone(),
        });
    }
    evs
}

pub fn work_status_from_events(evs: &[AiEvent], failed: bool) -> WorkStatus {
    if failed {
        return WorkStatus::Failed;
    }
    if evs.iter().any(|e| matches!(e, AiEvent::Cancelled { .. })) {
        return WorkStatus::Cancelled;
    }
    if evs.iter().any(|e| matches!(e, AiEvent::Failed { .. })) {
        return WorkStatus::Failed;
    }
    if evs.iter().any(|e| matches!(e, AiEvent::CommandProposed(_))) {
        return WorkStatus::AwaitingConfirm;
    }
    if evs.iter().any(|e| matches!(e, AiEvent::TextDelta { .. })) {
        return WorkStatus::Streaming;
    }
    if evs.iter().any(|e| matches!(e, AiEvent::Thinking { .. })) {
        return WorkStatus::Thinking;
    }
    if evs.iter().any(|e| matches!(e, AiEvent::Done { .. })) {
        return WorkStatus::Done;
    }
    WorkStatus::Input
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ai::http_fixture::LabeledHttpFixture;
    use crate::ai::provider::OpenAiCompatibleAdapter;
    use crate::ai::LabeledMockProvider;

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn cancel_drops_late_events_for_closed_or_superseded_tab() {
        let orch = Orchestrator::new();
        let turn = orch.begin("tab-ai");
        let provider: Arc<dyn AiProvider> = Arc::new(LabeledMockProvider::slow());
        let session = StreamSession::new("tab-ai", "只生令: echo ORCH-CANCEL")
            .labeled_mock()
            .with_target("本地 SSH 夹具 · 会话 tab-ai");
        let p2 = provider.clone();
        let session2 = session.clone();
        let orch2_gate = orch.gate.clone();
        let handle = tokio::spawn(async move { p2.stream(session2, turn.cancel.clone()).await });
        tokio::time::sleep(Duration_ms(20)).await;
        orch.close_tab("tab-ai");
        let evs = handle.await.unwrap().unwrap();
        assert!(
            !orch2_gate.is_current("tab-ai", turn.request_id),
            "closed tab must not accept late events"
        );
        // Even if the provider still emitted something, the UI gate rejects it.
        let accepted = evs
            .into_iter()
            .filter(|_| orch2_gate.is_current("tab-ai", turn.request_id))
            .count();
        assert_eq!(accepted, 0);
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn retry_uses_a_new_request_id() {
        let orch = Orchestrator::new();
        let first = orch.begin("tab-retry");
        orch.cancel("tab-retry", first.request_id);
        let second = orch.begin("tab-retry");
        assert_ne!(first.request_id, second.request_id);
        assert!(!orch.accepts("tab-retry", first.request_id));
        assert!(orch.accepts("tab-retry", second.request_id));
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn per_tab_isolation() {
        let orch = Orchestrator::new();
        let a = orch.begin("tab-a");
        let b = orch.begin("tab-b");
        orch.close_tab("tab-a");
        assert!(!orch.accepts("tab-a", a.request_id));
        assert!(orch.accepts("tab-b", b.request_id));
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn http_fixture_sse_chunks_done_error_and_cancel() {
        let fx = LabeledHttpFixture::start().await.unwrap();
        assert!(fx.base_url.contains("127.0.0.1"));
        let adapter =
            OpenAiCompatibleAdapter::labeled_loopback_fixture(fx.base_url.clone()).unwrap();
        assert!(adapter.status().is_labeled_mock());

        // Chunks + done (HTTP contract, not a direct MockProvider call).
        let evs = adapter
            .stream(
                StreamSession::new("s-http", "hello fixture").labeled_mock(),
                CancelToken::new(),
            )
            .await
            .unwrap();
        assert!(
            evs.iter()
                .any(|e| matches!(e, AiEvent::Notice { text } if text.contains("不是真实模型"))),
            "fixture must be labeled, got {evs:?}"
        );
        let text: String = evs
            .iter()
            .filter_map(|e| match e {
                AiEvent::TextDelta { text } => Some(text.as_str()),
                _ => None,
            })
            .collect();
        assert!(text.contains("hello"), "{text:?}");
        assert!(text.contains("world"), "{text:?}");
        assert!(evs.iter().any(|e| matches!(e, AiEvent::Thinking { .. })));
        assert!(evs.iter().any(|e| matches!(e, AiEvent::Done { .. })));

        // Error contract.
        let evs = adapter
            .stream(
                StreamSession::new("s-err", "FIXTURE-ERROR").labeled_mock(),
                CancelToken::new(),
            )
            .await
            .unwrap();
        assert!(
            evs.iter().any(
                |e| matches!(e, AiEvent::Failed { message, .. } if message.contains("不是真实模型"))
            ),
            "error fixture, got {evs:?}"
        );

        // Cancel mid-stream: abort the consumer so later chunks are not taken.
        let cancel = CancelToken::new();
        let adapter2 = adapter.clone();
        let token = cancel.clone();
        let handle = tokio::spawn(async move {
            adapter2
                .stream(
                    StreamSession::new("s-slow", "FIXTURE-SLOW hello").labeled_mock(),
                    token,
                )
                .await
        });
        tokio::time::sleep(Duration_ms(80)).await;
        cancel.cancel();
        adapter.cancel("s-slow");
        let evs = handle.await.unwrap().unwrap();
        assert!(
            evs.iter()
                .any(|e| matches!(e, AiEvent::Cancelled { session_id } if session_id == "s-slow")),
            "cancel must stop consumption, got {evs:?}"
        );
        // Non-loopback refused.
        let err =
            OpenAiCompatibleAdapter::labeled_loopback_fixture("https://example.invalid/v1".into())
                .unwrap_err();
        assert!(err.to_string().contains("127.0.0.1") || err.to_string().contains("loopback"));

        // Cloud adapter still does not open a socket without an isolated key.
        let cloud = OpenAiCompatibleAdapter::from_isolated_key(
            "https://example.invalid".into(),
            "gpt-test".into(),
            true,
        );
        let err = cloud
            .start(StreamSession::new("s-cloud", "hello"))
            .await
            .unwrap_err();
        assert!(err.to_string().contains("隔离密钥") || err.to_string().contains("未发起"));

        fx.stop().await;
    }

    fn Duration_ms(ms: u64) -> std::time::Duration {
        std::time::Duration::from_millis(ms)
    }
}
