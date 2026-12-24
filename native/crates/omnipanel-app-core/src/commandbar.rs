//! Port of official 0.8.58 CommandInput.submit + commandInputRouting.ts.
//! These are the original routing heuristics, NOT an execution safety allowlist.
//! Explicit # /agent routes take priority. Other shell commands are not restricted
//! to KNOWN_SHELL_VERBS. Caller must enforce trusted-idle/current-session guards.
use regex::Regex;
use std::sync::OnceLock;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CommandBarIntent {
    Empty,
    Shell(String),
    Ai(String),
    Plan(String),
}

const KNOWN_SHELL_VERBS: &[&str] = &[
    "apt",
    "apt-get",
    "brew",
    "cargo",
    "cat",
    "cd",
    "chmod",
    "chown",
    "cmake",
    "cp",
    "curl",
    "docker",
    "dnf",
    "echo",
    "find",
    "git",
    "go",
    "grep",
    "journalctl",
    "kubectl",
    "ls",
    "make",
    "man",
    "mkdir",
    "mv",
    "node",
    "npm",
    "pnpm",
    "pip",
    "python",
    "rm",
    "rsync",
    "scp",
    "sed",
    "ssh",
    "sudo",
    "systemctl",
    "tail",
    "tar",
    "touch",
    "wget",
    "yarn",
    "yum",
];
const NL_INTENT_PHRASES: &[&str] = &[
    "帮我",
    "帮我执行",
    "执行一下",
    "看一下",
    "查一下",
    "分析一下",
    "检查一下",
    "处理一下",
    "跑一下",
    "试一下",
    "给我",
    "请帮我",
    "能不能",
    "可以吗",
    "怎么样",
    "如何",
    "为什么",
    "是什么",
    "什么意思",
    "帮我看看",
    "帮我看",
    "帮我查",
    "帮我分析",
    "帮我检查",
    "帮我处理",
    "帮我跑",
    "帮我试",
    "上面这个",
    "这个命令",
    "这条命令",
    "刚才那个",
    "上一个命令",
];

struct Patterns {
    cjk: Regex,
    interactive: Regex,
    english: Regex,
    script: Regex,
    quotes: Vec<Regex>,
}
fn patterns() -> &'static Patterns {
    static P: OnceLock<Patterns> = OnceLock::new();
    P.get_or_init(||Patterns {
        cjk:Regex::new(r"[\p{Han}\p{Hiragana}\p{Katakana}\p{Hangul}]").unwrap(),
        interactive:Regex::new(r"(?i)\[(?:y/n|n/y|Y/N|yes/no|no/yes|o/k|ok/cancel|Ok/Cancel)\]|\(yes/no\)|\(y/n\)|press(?:\s+any\s+key|\s+enter|\s+q)?\s+to\s+continue|do\s+you\s+want\s+to\s+continue|continue\?").unwrap(),
        english:Regex::new(r"(?i)^(?:how|what|why|when|where|who|help|please|can you|could you|would you|do you|i need|tell me|show me|explain|analyze|analyse|list|check|find|install|setup|configure|fix|debug|troubleshoot|is there|are there)(?-u:\b)").unwrap(),
        script:Regex::new(r"(?i)\.(sh|bash|zsh|py|js|ts|mjs|cjs|exe|bat|cmd|ps1)$").unwrap(),
        quotes:vec![Regex::new(r"`[^`]*`").unwrap(),Regex::new(r#""[^"]*""#).unwrap(),Regex::new(r"'[^']*'").unwrap()],
    })
}
fn cjk_path(s: &str) -> bool {
    !s.chars().any(char::is_whitespace)
        && (s.starts_with(['.', '/', '~']) || patterns().script.is_match(s))
}
pub fn should_route_commandbar_to_ai(input: &str) -> bool {
    let s = input.trim();
    if s.is_empty() || s.starts_with('#') || s.starts_with("/agent ") || s.starts_with("!!") {
        return false;
    }
    let p = patterns();
    if p.interactive.is_match(s) {
        return false;
    }
    let first = s.chars().next().unwrap().to_string();
    if p.cjk.is_match(&first) {
        return !cjk_path(s);
    }
    if cjk_path(s) {
        return false;
    }
    // Preserve the official order and its deliberately simple paired-quote
    // stripping (backticks, double, single); do not invent shell parsing here.
    let mut unquoted = s.to_owned();
    for q in &p.quotes {
        unquoted = q.replace_all(&unquoted, "").into_owned();
    }
    if p.cjk.is_match(&unquoted) || NL_INTENT_PHRASES.iter().any(|x| unquoted.contains(x)) {
        return true;
    }
    let verb = s.split_whitespace().next().unwrap().to_lowercase();
    if KNOWN_SHELL_VERBS.contains(&verb.as_str()) {
        return false;
    }
    s.chars().any(char::is_whitespace)
        && !s.starts_with(['|', '&', ';', '>', '<', '`', '$'])
        && p.english.is_match(s)
}
pub fn commandbar_intent(input: &str) -> CommandBarIntent {
    let s = input.trim();
    if s.is_empty() {
        return CommandBarIntent::Empty;
    }
    if let Some(q) = s.strip_prefix('#').or_else(|| s.strip_prefix("/agent ")) {
        return if q.trim().is_empty() {
            CommandBarIntent::Empty
        } else {
            CommandBarIntent::Ai(q.trim().to_owned())
        };
    }
    if let Some(goal) = s.strip_prefix("!!plan ") {
        return CommandBarIntent::Plan(goal.trim().to_owned());
    }
    if should_route_commandbar_to_ai(s) {
        CommandBarIntent::Ai(s.to_owned())
    } else {
        CommandBarIntent::Shell(s.to_owned())
    }
}
/// Interactive PTY Enter is CR, not a text-file newline. POSIX tty input maps
/// CR appropriately; PowerShell PSReadLine treats LF/Ctrl-J as AddLine (`>>`).
/// This is an interactive-input protocol, independent of the GUI host OS/SSH.
/// Call only for explicit submission, never ordinary paste.
pub fn format_interactive_pty_command(command: &str) -> Vec<u8> {
    let s = command.replace("\r\n", "\n").replace('\r', "\n");
    let mut out = Vec::new();
    for line in s.split('\n') {
        out.extend_from_slice(line.as_bytes());
        out.push(b'\r');
    }
    out
}
/// Backwards-compatible name used by existing command-bar callers.
pub fn format_posix_command(command: &str) -> Vec<u8> {
    format_interactive_pty_command(command)
}
/// Same transport write used by NativeApp and exact-binary checks. Unknown/busy
/// prompts never accept commandbar bytes; raw terminal keys use a different path.
pub fn write_commandbar_shell(
    link: &crate::SshLink,
    prompt: &mut crate::ShellPromptTracker,
    command: &str,
) -> anyhow::Result<()> {
    anyhow::ensure!(
        prompt.state == crate::ShellRunState::Idle,
        "terminal is not at trusted idle"
    );
    anyhow::ensure!(!command.trim().is_empty(), "empty shell command");
    anyhow::ensure!(
        !command
            .chars()
            .any(|c| c.is_control() && !matches!(c, '\r' | '\n' | '\t')),
        "commandbar rejects terminal control bytes"
    );
    link.write(&format_posix_command(command))?;
    prompt.on_user_submit(command);
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn official_commandinput_routing_examples_and_non_allowlist() {
        for s in [
            "看看磁盘还剩多少",
            "重启 nginx",
            "how do I list docker containers",
            "please install nginx for me",
            "install docker on this host",
            "explainé output", // JavaScript \b is ASCII, unlike default Rust Unicode boundary
            "ls -s -a 上面这个命令帮我执行一下",
            "docker ps 看看容器",
            "git status 帮我查一下",
            "ls 帮我看看",
        ] {
            assert!(should_route_commandbar_to_ai(s), "{s}");
        }
        for s in [
            "./备份.sh",
            "脚本.py",
            "ls -la",
            "docker ps",
            "git status",
            "find . -name '*.ts'",
            "# 帮我查磁盘",
            "/agent 查日志",
            "!!",
            "Do you want to continue? [Y/n]",
            "Do you want to continue? [y/N]",
            "Continue? [yes/no]",
            "Press enter to continue",
            "Press Q to continue",
            r#"echo "你好""#,
            r#"git commit -m "修复""#,
            r#"printf "中文消息""#,
            "help",
            "find my files",
            "my_custom_tool --flag",
            "ABC=1 arbitrary_tool | cat",
            "printf '%s' 'how please 中文'",
        ] {
            assert!(!should_route_commandbar_to_ai(s), "{s}");
        }
    }
    #[test]
    fn explicit_intents_and_utf8_posix_formatting() {
        assert_eq!(
            commandbar_intent("# printf foo"),
            CommandBarIntent::Ai("printf foo".into())
        );
        assert_eq!(
            commandbar_intent("/agent explain output"),
            CommandBarIntent::Ai("explain output".into())
        );
        assert_eq!(
            commandbar_intent("!!plan inspect"),
            CommandBarIntent::Plan("inspect".into())
        );
        assert_eq!(
            commandbar_intent("printf '%s' '中文'"),
            CommandBarIntent::Shell("printf '%s' '中文'".into())
        );
        assert_eq!(
            format_posix_command("printf '甲'\r\nprintf '乙'"),
            "printf '甲'\rprintf '乙'\r".as_bytes()
        );
    }
}
