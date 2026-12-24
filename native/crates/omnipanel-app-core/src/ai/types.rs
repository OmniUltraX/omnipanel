use serde::{Deserialize, Serialize};

/// Official terminal input-mode IDs (`settingsStore.TerminalDefaultInputMode`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum TerminalInputMode {
    /// 直通 / Native. Official id: `interactive`.
    Interactive,
    /// 命令栏 / Command Bar. Official id: `external`.
    External,
}

impl TerminalInputMode {
    pub fn as_id(self) -> &'static str {
        match self {
            Self::Interactive => "interactive",
            Self::External => "external",
        }
    }

    pub fn zh_label(self) -> &'static str {
        match self {
            Self::Interactive => "直通",
            Self::External => "命令栏",
        }
    }

    pub fn from_id(id: &str) -> Option<Self> {
        match id {
            "interactive" => Some(Self::Interactive),
            "external" => Some(Self::External),
            _ => None,
        }
    }

    pub fn toggle(self) -> Self {
        match self {
            Self::Interactive => Self::External,
            Self::External => Self::Interactive,
        }
    }
}

impl Default for TerminalInputMode {
    fn default() -> Self {
        // Official default: terminalDefaultInputMode = "interactive"
        Self::Interactive
    }
}

/// Official Shell Agent phases (`shellAgentStore.ts`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ShellAgentPhase {
    Idle,
    Streaming,
    AwaitingApproval,
    AwaitingUserInput,
    Executing,
    Observing,
    Cancelled,
}

impl ShellAgentPhase {
    pub fn as_id(self) -> &'static str {
        match self {
            Self::Idle => "idle",
            Self::Streaming => "streaming",
            Self::AwaitingApproval => "awaiting_approval",
            Self::AwaitingUserInput => "awaiting_user_input",
            Self::Executing => "executing",
            Self::Observing => "observing",
            Self::Cancelled => "cancelled",
        }
    }

    pub fn from_id(id: &str) -> Option<Self> {
        match id {
            "idle" => Some(Self::Idle),
            "streaming" => Some(Self::Streaming),
            "awaiting_approval" => Some(Self::AwaitingApproval),
            "awaiting_user_input" => Some(Self::AwaitingUserInput),
            "executing" => Some(Self::Executing),
            "observing" => Some(Self::Observing),
            "cancelled" => Some(Self::Cancelled),
            _ => None,
        }
    }
}

/// UI-facing work state for both 直通 and 命令栏. Official Shell Agent
/// phases are preserved in [`ShellAgentPhase`]; this enum adds 完成 / 失败
/// and the 思考 / 流式输出 split the native chrome needs to show clearly.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WorkStatus {
    Input,
    Thinking,
    Streaming,
    AwaitingConfirm,
    Executing,
    Done,
    Cancelled,
    Failed,
}

impl WorkStatus {
    pub fn zh_label(self) -> &'static str {
        match self {
            Self::Input => "输入",
            Self::Thinking => "思考",
            Self::Streaming => "流式输出",
            Self::AwaitingConfirm => "待确认",
            Self::Executing => "执行",
            Self::Done => "完成",
            Self::Cancelled => "取消",
            Self::Failed => "失败",
        }
    }

    pub fn from_phase(
        phase: ShellAgentPhase,
        has_thinking: bool,
        has_text: bool,
        failed: bool,
        done: bool,
    ) -> Self {
        if failed {
            return Self::Failed;
        }
        match phase {
            ShellAgentPhase::Idle if done => Self::Done,
            ShellAgentPhase::Idle => Self::Input,
            ShellAgentPhase::Streaming if has_thinking && !has_text => Self::Thinking,
            ShellAgentPhase::Streaming => Self::Streaming,
            ShellAgentPhase::AwaitingApproval => Self::AwaitingConfirm,
            ShellAgentPhase::AwaitingUserInput => Self::Input,
            ShellAgentPhase::Executing => Self::Executing,
            ShellAgentPhase::Observing => Self::Streaming,
            ShellAgentPhase::Cancelled => Self::Cancelled,
        }
    }

    pub fn is_busy(self) -> bool {
        matches!(self, Self::Thinking | Self::Streaming | Self::Executing)
    }

    pub fn can_stop(self) -> bool {
        matches!(self, Self::Thinking | Self::Streaming | Self::Executing)
    }

    pub fn can_retry(self) -> bool {
        matches!(self, Self::Failed | Self::Cancelled)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ProviderStatus {
    Unconfigured,
    /// Local protocol test only. UI and events must keep this label visible.
    LabeledMock {
        label: &'static str,
    },
    Ready {
        backend: String,
    },
}

impl ProviderStatus {
    pub fn is_labeled_mock(&self) -> bool {
        matches!(self, Self::LabeledMock { .. })
    }
}

#[derive(Debug, Clone)]
pub struct StreamSession {
    pub session_id: String,
    pub prompt: String,
    pub labeled_mock: bool,
    /// Human label of the fixture session this proposal is bound to.
    pub target_label: String,
}

impl StreamSession {
    pub fn new(session_id: impl Into<String>, prompt: impl Into<String>) -> Self {
        Self {
            session_id: session_id.into(),
            prompt: prompt.into(),
            labeled_mock: false,
            target_label: String::new(),
        }
    }

    pub fn labeled_mock(mut self) -> Self {
        self.labeled_mock = true;
        self
    }

    pub fn with_target(mut self, label: impl Into<String>) -> Self {
        self.target_label = label.into();
        self
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PendingCommand {
    pub session_id: String,
    pub command: String,
    pub summary: String,
    /// Where this would run, e.g. "本地 SSH 夹具 · 127.0.0.1:1234".
    pub target_label: String,
    pub dangerous: bool,
    pub auto_execute: bool,
    pub confirm_label: String,
    pub second_confirm_label: Option<String>,
}

impl PendingCommand {
    /// Explicit fixture/session preview; never a vague "on the host".
    pub fn execution_preview(&self) -> String {
        let target = if self.target_label.trim().is_empty() {
            format!("当前夹具会话 {}", self.session_id)
        } else {
            format!("当前夹具会话 {}（{}）", self.session_id, self.target_label)
        };
        format!("将在{target}执行：{}", self.command)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ApprovalDecision {
    Approve,
    ConfirmDanger,
    Reject,
    Cancel,
}

impl PendingCommand {
    /// Returns the command text only when the official confirm path is satisfied.
    /// Generated commands never auto-execute (`auto_execute` is always treated as false).
    pub fn decide(&self, decision: ApprovalDecision) -> Option<String> {
        if self.auto_execute {
            return None;
        }
        match decision {
            ApprovalDecision::Approve if !self.dangerous => Some(self.command.clone()),
            ApprovalDecision::ConfirmDanger if self.dangerous => Some(self.command.clone()),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AiEvent {
    Notice { text: String },
    Thinking { text: String },
    TextDelta { text: String },
    CommandProposed(PendingCommand),
    Done { session_id: String },
    Failed { session_id: String, message: String },
    Cancelled { session_id: String },
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum AiError {
    #[error("{message}")]
    Unconfigured { message: String },
    #[error("{0}")]
    Failed(String),
    #[error("已取消")]
    Cancelled,
}
