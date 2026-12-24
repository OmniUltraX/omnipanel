use omnipanel_app_core::ai::{
    ApprovalSlot, PendingCommand, ShellAgentPhase, TerminalInputMode, WorkStatus,
};
use omnipanel_app_core::{
    AiTimelineTurn, CancelToken, RequestId, ShellPromptTracker, SshLink, VtTerminal,
};

fn next_generation() -> u64 {
    static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
    NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
}

/// Per-terminal-tab session. Independent VT and optional SSH link.
pub struct TerminalSession {
    pub vt: VtTerminal,
    pub document: crate::document::TerminalDocument,
    pub document_scroll: gpui_kit::ScrollHandle,
    pub ssh: Option<SshLink>,
    pub connecting: bool,
    pub connect_cancel: Option<CancelToken>,
    pub generation: u64,
    pub dropped: u64,
    pub term_cols: u16,
    pub term_rows: u16,
    pub alt_screen: bool,
    pub typed_line: String,
    pub utf8_buf: Vec<u8>,
    pub input_mode: TerminalInputMode,
    pub agent_phase: ShellAgentPhase,
    pub work_status: WorkStatus,
    pub pending: Option<PendingCommand>,
    pub ai_notice: Option<String>,
    pub ai_stream: String,
    pub ai_thinking: String,
    pub last_prompt: String,
    pub ai_request: Option<RequestId>,
    pub ai_cancel: Option<CancelToken>,
    pub approval_slot: Option<ApprovalSlot>,
    pub prompt: ShellPromptTracker,
    pub pump_started: bool,
    pub connection_id: String,
    pub ai_timeline: Vec<AiTimelineTurn>,
    pub history_session_id: String,
    pub history_browse: omnipanel_app_core::terminal_history::CommandHistoryBrowse,
    pub command_draft: String,
    pub submitted_history_id: Option<String>,
}

impl TerminalSession {
    pub fn renew_generation(&mut self) {
        self.generation = next_generation();
        self.submitted_history_id = None; // A previous transport cannot complete a new command.
    }
    pub fn new(connection_id: impl Into<String>, cols: u16, rows: u16) -> Self {
        Self::new_with_scrollback(
            connection_id,
            cols,
            rows,
            omnipanel_app_core::DEFAULT_HISTORY_LINES,
        )
    }

    pub fn new_with_scrollback(
        connection_id: impl Into<String>,
        cols: u16,
        rows: u16,
        scrollback: usize,
    ) -> Self {
        Self {
            vt: VtTerminal::new_with_history(cols as usize, rows as usize, scrollback.max(1)),
            document: Default::default(),
            document_scroll: gpui_kit::ScrollHandle::new(),
            ssh: None,
            connecting: false,
            connect_cancel: None,
            generation: next_generation(),
            dropped: 0,
            term_cols: cols,
            term_rows: rows,
            alt_screen: false,
            typed_line: String::new(),
            utf8_buf: Vec::new(),
            input_mode: TerminalInputMode::default(),
            agent_phase: ShellAgentPhase::Idle,
            work_status: WorkStatus::Input,
            pending: None,
            ai_notice: None,
            ai_stream: String::new(),
            ai_thinking: String::new(),
            last_prompt: String::new(),
            ai_request: None,
            ai_cancel: None,
            approval_slot: None,
            prompt: ShellPromptTracker::new(),
            pump_started: false,
            connection_id: connection_id.into(),
            ai_timeline: Vec::new(),
            history_session_id: omnipanel_app_core::terminal_history::unique_history_id("tab"),
            history_browse: Default::default(),
            command_draft: String::new(),
            submitted_history_id: None,
        }
    }

    pub fn connected(&self) -> bool {
        self.ssh.as_ref().is_some_and(|link| !link.is_closed())
    }

    pub fn ssh_label(&self) -> &'static str {
        if self.connecting {
            "连接中"
        } else if self.connected() {
            "已连接"
        } else {
            "未连接"
        }
    }

    pub fn reset_line_buffer(&mut self) {
        self.typed_line.clear();
        self.utf8_buf.clear();
    }

    pub fn current_turn_mut(&mut self) -> Option<&mut AiTimelineTurn> {
        self.ai_timeline.last_mut()
    }
}
