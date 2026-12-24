//! Official 0.8.58 routing: `shouldRouteInputToAi` + `decidePassthroughEnter`.

/// Official `decidePassthroughEnter` outcomes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PassthroughDecision {
    Passthrough,
    RouteAi { query: String },
    ApprovePending,
}

#[derive(Debug, Clone, Default)]
pub struct DecideContext {
    pub passthrough_ai_enter_enabled: bool,
    pub alt_screen: bool,
    pub reverse_search: bool,
    pub agent_executing: bool,
    pub user_typing: bool,
    pub command_running: bool,
    pub awaiting_approval: bool,
    /// Official: IME / unreliable line buffer must not fail-open into AI.
    pub line_reliable: bool,
    pub line: String,
}

pub fn decide_passthrough_enter(ctx: &DecideContext) -> PassthroughDecision {
    // Official `decidePassthroughEnter`: confirm-card empty Enter is decided
    // before the commandRunning / NL gates, but still blocked by TUI /
    // reverse-search / agent-executing / user-typing.
    if ctx.awaiting_approval
        && ctx.line.trim().is_empty()
        && !ctx.user_typing
        && !ctx.alt_screen
        && !ctx.reverse_search
        && !ctx.agent_executing
    {
        return PassthroughDecision::ApprovePending;
    }
    if ctx.alt_screen
        || ctx.reverse_search
        || ctx.agent_executing
        || ctx.user_typing
        || ctx.command_running
    {
        return PassthroughDecision::Passthrough;
    }
    if !ctx.passthrough_ai_enter_enabled {
        return PassthroughDecision::Passthrough;
    }
    if !ctx.line_reliable {
        return PassthroughDecision::Passthrough;
    }
    let query = ctx.line.trim();
    if query.is_empty() || !should_route_input_to_ai(query) {
        return PassthroughDecision::Passthrough;
    }
    PassthroughDecision::RouteAi {
        query: query.to_string(),
    }
}

const KNOWN_SHELL_VERBS: &[&str] = &[
    "ls",
    "cd",
    "pwd",
    "cat",
    "echo",
    "grep",
    "rg",
    "find",
    "sed",
    "awk",
    "git",
    "ssh",
    "scp",
    "rsync",
    "curl",
    "wget",
    "docker",
    "kubectl",
    "npm",
    "pnpm",
    "yarn",
    "cargo",
    "make",
    "sudo",
    "apt",
    "yum",
    "dnf",
    "pacman",
    "brew",
    "systemctl",
    "journalctl",
    "ps",
    "top",
    "htop",
    "kill",
    "chmod",
    "chown",
    "tar",
    "zip",
    "unzip",
    "vim",
    "nvim",
    "nano",
    "less",
    "more",
    "head",
    "tail",
    "cp",
    "mv",
    "rm",
    "mkdir",
    "touch",
    "export",
    "source",
    "bash",
    "zsh",
    "sh",
    "python",
    "python3",
    "node",
    "ruby",
    "perl",
    "java",
    "go",
];

pub fn is_known_shell_verb(token: &str) -> bool {
    let verb = token
        .trim()
        .trim_start_matches("./")
        .split(|c: char| c == '/' || c == '\\')
        .last()
        .unwrap_or(token);
    KNOWN_SHELL_VERBS.contains(&verb.to_ascii_lowercase().as_str())
}

fn is_cjk(ch: char) -> bool {
    matches!(ch,
        '\u{4E00}'..='\u{9FFF}'
        | '\u{3400}'..='\u{4DBF}'
        | '\u{3040}'..='\u{30FF}'
        | '\u{AC00}'..='\u{D7AF}')
}

const INTENT_PHRASES: &[&str] = &[
    "帮我",
    "帮忙",
    "请帮",
    "请你",
    "看一下",
    "查看",
    "告诉我",
    "怎么",
    "如何",
    "为什么",
    "能否",
    "可以帮",
    "我想",
    "我要",
    "列出",
    "检查",
];

/// Official-inspired NL detector. Conservative: known verbs stay commands.
pub fn should_route_input_to_ai(input: &str) -> bool {
    let text = input.trim();
    if text.is_empty() {
        return false;
    }
    if text.starts_with('#') || text.starts_with('!') || text.starts_with("/agent") {
        return false;
    }
    let first = text.split_whitespace().next().unwrap_or("");
    if is_known_shell_verb(first) {
        return false;
    }
    if first.starts_with('-') {
        return false;
    }
    let first_ch = text.chars().next().unwrap_or('\0');
    if is_cjk(first_ch) {
        // Paths or script-like first tokens stay commands.
        if first.contains('/') || first.contains('\\') || first.contains('.') {
            return false;
        }
        return true;
    }
    let outside_quotes = strip_quoted(text);
    if outside_quotes.chars().any(is_cjk) {
        return true;
    }
    if INTENT_PHRASES.iter().any(|p| text.contains(p)) {
        return true;
    }
    // English question / request without a known verb.
    let lower = text.to_ascii_lowercase();
    if lower.ends_with('?')
        || lower.starts_with("what ")
        || lower.starts_with("how ")
        || lower.starts_with("why ")
        || lower.starts_with("please ")
        || lower.starts_with("can you ")
        || lower.starts_with("could you ")
        || lower.starts_with("show me ")
        || lower.starts_with("tell me ")
    {
        return true;
    }
    false
}

fn strip_quoted(text: &str) -> String {
    let mut out = String::new();
    let mut quote: Option<char> = None;
    for ch in text.chars() {
        match quote {
            Some(q) if ch == q => quote = None,
            Some(_) => {}
            None if ch == '\'' || ch == '"' => quote = Some(ch),
            None => out.push(ch),
        }
    }
    out
}
