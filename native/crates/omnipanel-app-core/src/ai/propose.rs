//! Map a prompt to a reviewable command, and gate writes onto the current
//! fixture session. Generated commands never auto-execute; only harmless
//! commands may be written to a PTY after explicit approval.

use super::types::{ApprovalDecision, PendingCommand};

/// Non-destructive second-confirm entry. Harmless echo; never used to run rm.
pub const HIGH_RISK_REVIEW_COMMAND: &str = "echo MOCK-HIGH-RISK-REVIEW";

pub fn is_high_risk_review_command(command: &str) -> bool {
    command.trim() == HIGH_RISK_REVIEW_COMMAND
}

/// Documented, human-readable continuation request for the local two-step
/// fixture tool loop. Used by both the GUI IR scripted provider and the
/// loopback HTTP SSE fixture. Not a hidden token.
pub const MULTI_STEP_HINT: &str = "然后继续下一条夹具命令";
/// Standalone documented request (no explicit first echo). First command
/// defaults to [`FIRST_DEFAULT_MULTI_STEP`].
pub const MULTI_STEP_STANDALONE: &str = "请连续执行两条夹具命令";
pub const FIRST_DEFAULT_MULTI_STEP: &str = "echo MOCK-ROUND8-FIRST";
pub const SECOND_FIXTURE_COMMAND: &str = "echo MOCK-ROUND8-SECOND";

pub fn prompt_requests_multi_step(prompt: &str) -> bool {
    prompt.contains(MULTI_STEP_HINT)
        || prompt.contains(MULTI_STEP_STANDALONE)
        // Compatibility alias only; not the documented GUI trigger.
        || prompt.contains("FIXTURE-SECOND-TOOL")
}

/// Drop the continuation phrase so the first command is just the leading echo.
pub fn strip_multi_step_request(prompt: &str) -> String {
    let mut s = prompt.to_string();
    for marker in [
        MULTI_STEP_HINT,
        MULTI_STEP_STANDALONE,
        "FIXTURE-SECOND-TOOL",
    ] {
        if let Some(idx) = s.find(marker) {
            s = s[..idx].to_string();
        }
    }
    s.trim_end_matches(|c: char| {
        matches!(c, '\u{ff0c}' | ',' | '\u{ff1b}' | ';' | ' ' | '\t' | '\n')
    })
    .trim()
    .to_string()
}

pub fn wants_multi_step_followup(user_prompt: &str, tool_result_count: usize) -> bool {
    prompt_requests_multi_step(user_prompt) && tool_result_count == 1
}

const HARMLESS_VERBS: &[&str] = &[
    "echo", "ls", "pwd", "date", "whoami", "true", "false", "printf", "basename", "dirname",
    "uname", "id", "head", "tail", "wc", "cat",
];

const DANGEROUS_VERBS: &[&str] = &[
    "rm",
    "mv",
    "dd",
    "mkfs",
    "shutdown",
    "reboot",
    "poweroff",
    "halt",
    "kill",
    "pkill",
    "chmod",
    "chown",
    "sudo",
    "su",
    "wget",
    "curl",
    "ssh",
    "scp",
    "rsync",
    "nc",
    "ncat",
    "python",
    "perl",
    "ruby",
    "bash",
    "sh",
    "zsh",
    "tee",
    "install",
    "mount",
    "umount",
    "systemctl",
    "service",
    "apt",
    "dnf",
    "yum",
    "pacman",
    "brew",
    "docker",
    "kubectl",
    "chmod",
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ApprovalOutcome {
    Write { session_id: String, bytes: Vec<u8> },
    NeedSecondConfirm,
    Cancelled,
    Refused { message: String },
}

pub fn is_harmless_command(command: &str) -> bool {
    let trimmed = command.trim();
    if trimmed.is_empty() {
        return false;
    }
    if command.chars().any(char::is_control) || trimmed.contains('`')
        || trimmed.contains("$(")
        || trimmed.contains("${")
        || trimmed.contains('|')
        || trimmed.contains('>')
        || trimmed.contains('<')
        || trimmed.contains('&')
        || trimmed.contains(';')
        || trimmed.contains('\n')
    {
        return false;
    }
    let Some(verb) = first_verb(trimmed) else {
        return false;
    };
    HARMLESS_VERBS.contains(&verb.as_str())
}

fn first_verb(command: &str) -> Option<String> {
    let token = command.split_whitespace().next()?.trim();
    let verb = token
        .trim_start_matches("./")
        .split(|c: char| c == '/' || c == '\\')
        .last()
        .unwrap_or(token);
    Some(verb.to_ascii_lowercase())
}

fn looks_dangerous(command: &str) -> bool {
    if is_harmless_command(command) {
        return false;
    }
    command
        .split(|c: char| c.is_whitespace() || matches!(c, ';' | '|' | '&' | '`' | '\n'))
        .filter(|t| !t.is_empty())
        .any(|t| {
            let verb = t
                .trim_start_matches("./")
                .split(|c: char| c == '/' || c == '\\')
                .last()
                .unwrap_or(t)
                .to_ascii_lowercase();
            DANGEROUS_VERBS.contains(&verb.as_str())
        })
}

/// Build a review card from the user's request. An `echo …` in the prompt
/// must be proposed as that echo, never as a hardcoded `ls -la`.
pub fn propose_from_prompt(prompt: &str, session_id: &str, target_label: &str) -> PendingCommand {
    let command = command_from_prompt(prompt);
    let dangerous = looks_dangerous(&command)
        || !is_harmless_command(&command)
        || is_high_risk_review_command(&command);
    PendingCommand {
        session_id: session_id.to_string(),
        command,
        summary: "准备执行以下命令：".into(),
        target_label: target_label.to_string(),
        dangerous,
        auto_execute: false,
        confirm_label: "同意并执行".into(),
        second_confirm_label: if dangerous {
            Some("确认执行".into())
        } else {
            None
        },
    }
}

pub fn command_from_prompt(prompt: &str) -> String {
    let text = strip_prefixes(prompt.trim());
    if prompt_requests_multi_step(&text) {
        let head = strip_multi_step_request(&text);
        if head.is_empty() {
            return FIRST_DEFAULT_MULTI_STEP.into();
        }
        return command_from_core(&head);
    }
    command_from_core(&text)
}

fn command_from_core(text: &str) -> String {
    if text.contains("MOCK-HIGH-RISK-REVIEW") {
        return HIGH_RISK_REVIEW_COMMAND.into();
    }
    if let Some(echo) = extract_echo_command(&text) {
        return echo;
    }
    if let Some(cmd) = extract_leading_command(&text) {
        return cmd;
    }
    if is_list_dir_intent(&text) {
        return "ls -la".into();
    }
    // Do not invent a fixed ls when the user gave some other text; keep it
    // reviewable as a harmless echo of that text.
    let snippet: String = text.chars().take(80).collect();
    let snippet = snippet.replace(['\n', '\r'], " ");
    if snippet.is_empty() {
        "echo MOCK-EMPTY".into()
    } else {
        format!("echo {snippet}")
    }
}

fn strip_prefixes(text: &str) -> String {
    let mut s = text.trim().to_string();
    const PREFIXES: &[&str] = &[
        "只生令:",
        "只生令：",
        "只生成令:",
        "只生成令：",
        "只生成命令:",
        "只生成命令：",
        "只生成:",
        "只生成：",
        "生成命令:",
        "生成命令：",
        "请生成:",
        "请生成：",
        "命令:",
        "命令：",
    ];
    let mut changed = true;
    while changed {
        changed = false;
        let t = s.trim().to_string();
        for p in PREFIXES {
            if let Some(rest) = t.strip_prefix(p) {
                s = rest.trim().to_string();
                changed = true;
                break;
            }
        }
    }
    s
}

fn is_ident_byte(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b == b'_' || b == b'-'
}

fn extract_echo_command(text: &str) -> Option<String> {
    let lower = text.to_ascii_lowercase();
    let mut i = 0;
    while i < lower.len() {
        let Some(rel) = lower[i..].find("echo") else {
            break;
        };
        let at = i + rel;
        let before_ok = at == 0 || !is_ident_byte(lower.as_bytes()[at - 1]);
        let after = at + 4;
        let after_ok = after == lower.len() || !is_ident_byte(lower.as_bytes()[after]);
        if before_ok && after_ok && text.is_char_boundary(at) {
            let mut cmd = text[at..].trim();
            if let Some(n) = cmd.find(['\n', '；', '。']) {
                cmd = cmd[..n].trim();
            }
            let cmd = cmd
                .trim_end_matches(|c: char| matches!(c, '.' | '!' | '?' | '：' | ':' | '。'))
                .trim();
            if !cmd.is_empty() {
                return Some(cmd.to_string());
            }
        }
        i = at.saturating_add(4);
    }
    None
}

fn extract_leading_command(text: &str) -> Option<String> {
    let line = text.lines().next().unwrap_or(text).trim();
    let verb = first_verb(line)?;
    if HARMLESS_VERBS.contains(&verb.as_str()) || DANGEROUS_VERBS.contains(&verb.as_str()) {
        return Some(
            line.trim_end_matches(|c: char| matches!(c, '.' | '!' | '?' | '：' | ':'))
                .trim()
                .to_string(),
        );
    }
    None
}

fn is_list_dir_intent(text: &str) -> bool {
    let t = text.to_ascii_lowercase();
    t.contains("列出") && (t.contains("目录") || t.contains("文件") || t.contains("当前"))
        || t.contains("list dir")
        || t.contains("list the directory")
        || t.contains("list files")
}

/// Gate an approval: write only a harmless command to the *same* fixture
/// session that owns the review card. Destructive commands stay unwritten.
pub fn resolve_approved_write(
    pending: &PendingCommand,
    decision: ApprovalDecision,
    expected_session_id: &str,
) -> ApprovalOutcome {
    if pending.auto_execute {
        return ApprovalOutcome::Refused {
            message: "拒绝自动执行 AI 命令。".into(),
        };
    }
    match decision {
        ApprovalDecision::Cancel | ApprovalDecision::Reject => ApprovalOutcome::Cancelled,
        ApprovalDecision::Approve if pending.dangerous => ApprovalOutcome::NeedSecondConfirm,
        ApprovalDecision::Approve | ApprovalDecision::ConfirmDanger => {
            if pending.session_id != expected_session_id {
                return ApprovalOutcome::Refused {
                    message: format!(
                        "这条提案属于夹具会话 {}，当前会话是 {}，未写入任何 PTY。",
                        pending.session_id, expected_session_id
                    ),
                };
            }
            if !is_harmless_command(&pending.command) {
                return ApprovalOutcome::Refused {
                    message: "只允许在当前夹具会话执行只读/无害命令，已拒绝写入 PTY。".into(),
                };
            }
            // Use the same actual Enter encoding as the command bar. LF is
            // PSReadLine AddLine, leaving an unexecuted continuation prompt.
            let bytes = crate::commandbar::format_interactive_pty_command(&pending.command);
            ApprovalOutcome::Write {
                session_id: pending.session_id.clone(),
                bytes,
            }
        }
    }
}

#[cfg(test)]
mod interactive_enter_regression {
    #[test]
    fn approval_uses_enter_not_powershell_add_line_and_rejects_control_injection() {
        use super::*;
        let mut pending=propose_from_prompt("echo ('PROVIDER-' + 'FIRST')","tab-ps","PowerShell");
        match resolve_approved_write(&pending,ApprovalDecision::Approve,"tab-ps") {
            ApprovalOutcome::Write{bytes,..}=>assert_eq!(bytes,b"echo ('PROVIDER-' + 'FIRST')\r"),
            other=>panic!("{other:?}"),
        }
        pending.command="echo SAFE\rrm BAD".into();
        assert!(matches!(resolve_approved_write(&pending,ApprovalDecision::Approve,"tab-ps"),ApprovalOutcome::Refused{..}));
    }
}
