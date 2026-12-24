//! How paste and Enter should land, depending on the official input mode.
//! Kept free of GPUI so the routing can be unit-tested without a window.

use omnipanel_app_core::ai::TerminalInputMode;

/// Where a visible 粘贴 action (toolbar or the terminal paste keys) should go.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PasteTarget {
    /// 直通 (`interactive`): write to the PTY, honoring bracketed paste.
    Terminal,
    /// 命令栏 (`external`): insert into the bottom command input. Never write
    /// the clipboard into the PTY in this mode (that would bypass confirm).
    CommandBar,
}

pub fn paste_target(mode: TerminalInputMode) -> PasteTarget {
    match mode {
        TerminalInputMode::Interactive => PasteTarget::Terminal,
        TerminalInputMode::External => PasteTarget::CommandBar,
    }
}

/// 命令栏：Enter 提交当前输入（走确认，不自动执行）。Shift+Enter 不提交。
/// 直通：Enter 不走这条路径，由 PTY / 智能 Enter 门闩处理。
pub fn command_bar_enter_submits(shift: bool) -> bool {
    !shift
}

/// IR / fixture debug lines that must not dominate the confirm card.
pub fn is_ai_debug_detail(text: &str) -> bool {
    let t = text;
    t.contains("omni_terminal_exec")
        || t.contains("官方编排")
        || t.contains("IR/SSE")
        || t.contains("夹具思考")
        || t.contains("tool-call")
}

pub fn clipboard_text_from_item(text: Option<&str>) -> Option<String> {
    let s = text?.to_string();
    if s.is_empty() {
        None
    } else {
        Some(s)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn paste_follows_official_mode() {
        assert_eq!(
            paste_target(TerminalInputMode::Interactive),
            PasteTarget::Terminal
        );
        assert_eq!(
            paste_target(TerminalInputMode::External),
            PasteTarget::CommandBar
        );
    }

    #[test]
    fn command_bar_enter_not_shift() {
        assert!(command_bar_enter_submits(false));
        assert!(!command_bar_enter_submits(true));
    }

    #[test]
    fn folds_ir_debug_but_keeps_plain_status() {
        assert!(is_ai_debug_detail(
            "官方编排工具调用 omni_terminal_exec（本地官方编排 IR/SSE 夹具，不是真实模型）"
        ));
        assert!(is_ai_debug_detail(
            "夹具思考：准备通过官方编排提出命令（不是真实模型）"
        ));
        assert!(!is_ai_debug_detail("待确认"));
        assert!(!is_ai_debug_detail("准备执行以下命令"));
    }
}
