//! Pure model for official-style inline terminal AI cards.
//! Cards live in the session timeline; they must not invent PTY output,
//! and they are not a fixed overlay that covers the live VT.

/// How a proposed command was (or was not) confirmed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConfirmState {
    None,
    Pending,
    Approved,
    Cancelled,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExecutionResult {
    pub exit_code: i32,
    pub output: String,
    pub truncated: bool,
}

/// One user NL turn, rendered inline in the terminal stream.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AiTimelineTurn {
    pub user_text: String,
    pub user_echoed: bool,
    pub thinking: String,
    pub thinking_expanded: bool,
    pub details_expanded: bool,
    /// Local application/provider error; never presented as model output.
    pub notice: Option<String>,
    pub command: Option<String>,
    pub confirm: ConfirmState,
    /// AI follow-up text only. Never filled with fabricated shell output.
    pub followup: String,
    /// Text streamed before a command proposal stays above that command.
    /// Post-approval text remains in followup and is painted after PTY output.
    pub preface: String,
    pub target_hint: String,
    /// Exact bounded capture, never inferred from a model's natural language.
    pub result: Option<ExecutionResult>,
}

impl AiTimelineTurn {
    pub fn start(user_text: impl Into<String>) -> Self {
        Self {
            user_text: user_text.into(),
            user_echoed: false,
            thinking: String::new(),
            thinking_expanded: false,
            details_expanded: false,
            notice: None,
            command: None,
            confirm: ConfirmState::None,
            followup: String::new(),
            preface: String::new(),
            target_hint: "将在当前会话执行".into(),
            result: None,
        }
    }

    pub fn on_thinking(&mut self, text: &str) {
        if text.is_empty() {
            return;
        }
        if !self.thinking.is_empty() {
            self.thinking.push(' ');
        }
        self.thinking.push_str(text);
    }

    pub fn on_proposed(&mut self, command: impl Into<String>) {
        self.preface = std::mem::take(&mut self.followup);
        self.command = Some(command.into());
        self.confirm = ConfirmState::Pending;
    }

    pub fn on_followup_delta(&mut self, text: &str) {
        self.followup.push_str(text);
    }

    /// Mark approved. Does not attach or invent PTY/command output.
    pub fn on_approved(&mut self) {
        if self.confirm == ConfirmState::Pending {
            self.confirm = ConfirmState::Approved;
            self.target_hint = "执行中".into();
        }
    }

    pub fn on_cancelled(&mut self) {
        if self.confirm == ConfirmState::Pending || self.confirm == ConfirmState::None {
            self.confirm = ConfirmState::Cancelled;
            self.target_hint = "已取消".into();
        }
    }

    pub fn on_execution_finished(&mut self, exit: Option<i32>) {
        if self.confirm == ConfirmState::Approved {
            self.target_hint = match exit {
                Some(code) => format!("已执行 · 退出码 {code}"),
                None => "执行已结束 · 退出码未知".into(),
            };
        }
    }

    pub fn thinking_label(&self, still_thinking: bool) -> &'static str {
        if still_thinking && self.confirm == ConfirmState::None {
            "思考中"
        } else if self.thinking.is_empty() && !still_thinking {
            ""
        } else {
            "思考完成"
        }
    }
}

/// Number of leading snapshot rows that contain visible text.
/// Trailing blank rows are not counted so inline cards can sit under the prompt.
pub fn used_snapshot_rows(lines: &[String]) -> usize {
    lines
        .iter()
        .rposition(|l| !l.trim().is_empty())
        .map(|i| i + 1)
        .unwrap_or(0)
}

/// When a TUI or busy command owns the PTY, the VT takes the full pane
/// and inline cards are not inserted into the stream.
pub fn tui_takes_full_pane(alt_screen: bool, blocks_nl_ai: bool) -> bool {
    alt_screen || blocks_nl_ai
}

/// Tab chrome: official "本地终端 · {title}", without inventing remote hosts.
pub fn session_tab_title(base: &str, prompt: &str) -> String {
    let prompt = prompt.trim();
    let short = if prompt.chars().count() > 16 {
        let s: String = prompt.chars().take(16).collect();
        format!("{s}…")
    } else {
        prompt.to_string()
    };
    if short.is_empty() {
        base.to_string()
    } else {
        format!("{base} · {short}")
    }
}

/// Honest toolbar size chip. Linux fixture only; never claims Windows or a fake host.
pub fn toolbar_size_chip(cols: u16, rows: u16) -> String {
    format!("bash · Linux · {cols}×{rows}")
}

/// Regression: timeline records confirm state without fabricating PTY output.
pub fn exercise_inline_ai_timeline() -> Result<(), String> {
    let mut turn = AiTimelineTurn::start("帮我运行终端模块测试");
    turn.on_thinking("先查看清单");
    if turn.thinking_label(true) != "思考中" {
        return Err(format!(
            "expected 思考中, got {}",
            turn.thinking_label(true)
        ));
    }
    turn.on_proposed("echo FIXTURE-INLINE-OK");
    if turn.confirm != ConfirmState::Pending {
        return Err("proposal should be pending".into());
    }
    if turn.followup.contains("ok. 18 passed") || turn.followup.contains("FIXTURE-INLINE-OK") {
        return Err("timeline must not pre-fill command output".into());
    }
    turn.on_approved();
    if turn.confirm != ConfirmState::Approved {
        return Err("approve should mark Approved".into());
    }
    if !turn.followup.is_empty() {
        return Err("approve must not invent follow-up or PTY text".into());
    }
    turn.on_followup_delta("终端模块测试已完成，未发现失败项。");
    if !turn.followup.contains("未发现失败项") {
        return Err("follow-up should record real AI text only".into());
    }

    let mut cancelled = AiTimelineTurn::start("再检查一下工作区状态");
    cancelled.on_proposed("git status --short");
    cancelled.on_cancelled();
    if cancelled.target_hint != "已取消" {
        return Err("cancelled target hint must not promise execution".into());
    }
    turn.on_execution_finished(Some(0));
    if turn.target_hint != "已执行 · 退出码 0" {
        return Err("real exit status not recorded".into());
    }
    if cancelled.confirm != ConfirmState::Cancelled {
        return Err("cancel should mark Cancelled".into());
    }

    if used_snapshot_rows(&["mvp$ ls".into(), "".into(), "  ".into()]) != 1 {
        return Err("used_snapshot_rows should drop trailing blanks".into());
    }
    if tui_takes_full_pane(true, false) != true || tui_takes_full_pane(false, false) != false {
        return Err("tui_takes_full_pane mismatch".into());
    }
    let title = session_tab_title("本地终端", "帮我运行终端模块测试");
    if !title.starts_with("本地终端 · ") {
        return Err(format!("unexpected tab title {title}"));
    }
    if toolbar_size_chip(128, 36) != "bash · Linux · 128×36" {
        return Err("toolbar chip mismatch".into());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn session_titles_do_not_invent_ssh_test_identity() {
        assert_eq!(session_tab_title("本地终端", "请求"), "本地终端 · 请求");
        assert_eq!(
            session_tab_title("SSH · staging", "请求"),
            "SSH · staging · 请求"
        );
        assert_eq!(session_tab_title("本地终端", ""), "本地终端");
        assert_eq!(
            session_tab_title("SSH 测试会话", "请求"),
            "SSH 测试会话 · 请求"
        );
    }

    #[test]
    fn inline_timeline_does_not_fake_pty_output() {
        exercise_inline_ai_timeline().expect("timeline contract");
    }

    #[test]
    fn used_rows_and_tui_gate() {
        assert_eq!(used_snapshot_rows(&[]), 0);
        assert_eq!(used_snapshot_rows(&["   ".into()]), 0);
        assert_eq!(
            used_snapshot_rows(&["dev@linux:~$ hi".into(), "".into()]),
            1
        );
        assert!(tui_takes_full_pane(true, false));
        assert!(tui_takes_full_pane(false, true));
        assert!(!tui_takes_full_pane(false, false));
    }
}
