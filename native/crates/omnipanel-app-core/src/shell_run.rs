//! Official-aligned shell run / prompt lifecycle for the native fixture.
//!
//! Official 0.8.58 production does not treat `commandRunning` as the source of
//! truth (`decidePassthroughEnter` falls back to `runStateStore.isCommandLive`)
//! and uses shell-integration OSC 133:
//!   - `133;C` command start (Busy / isCommandLive)
//!   - `133;D;<ec>` command end
//!   - `133;A` prompt start / trusted prompt ready (Idle)
//! Official comments also note that programs such as `top` / `python` may never
//! enter the alternate screen; leaving Busy then depends on OSC 133 D/A, not
//! CSI 1049. This host's procps `top` paints the primary buffer and emits no
//! 1049, so `alt_screen` alone cannot protect a TUI.
//!
//! Architectural boundary:
//! - Interactive (直通) NL Enter is allowed only after a *trusted* prompt is
//!   restored (`ShellRunState::Idle`).
//! - `Unknown` (no trusted prompt yet, or marks missing) and `Busy` never
//!   auto-route to AI. This is fail-closed, not a disable of interactive
//!   routing at a real idle prompt.
//! - The in-process fixture now runs bash with a slim OSC 133 hook (subset of
//!   official `bash.sh`, no ~/.bashrc). When marks are absent, a conservative
//!   heuristic is used: a last line of `mvp$ sleep 60` is *not* idle; only a
//!   bare `mvp$` prompt counts, and only after the submitted command has been
//!   accepted (a later newline). A primary-buffer TUI with no prompt prefix
//!   stays Busy.
//! - Confirm, tab isolation, and "never auto-write model text to the PTY"
//!   stay unchanged.

use anyhow::{bail, Result};
use std::borrow::Cow;
use std::time::{Duration, Instant};

use crate::ai::{decide_passthrough_enter, DecideContext, PassthroughDecision};
use crate::ssh_link::{SshLink, SshLinkEvent};
use crate::vt::VtTerminal;

/// Visible fixture prompt used by the in-process SSH shell.
pub const FIXTURE_PROMPT: &str = "mvp$";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ShellRunState {
    /// No trusted prompt observed yet. Must not auto-route NL Enter to AI.
    #[default]
    Unknown,
    /// Official-equivalent: OSC 133;A, or a verified bare fixture prompt.
    Idle,
    /// OSC 133;C, a submitted command, or a TUI (including primary-buffer top).
    Busy,
}

impl ShellRunState {
    pub fn blocks_nl_ai(self) -> bool {
        !matches!(self, Self::Idle)
    }

    pub fn status_suffix(self) -> &'static str {
        match self {
            Self::Unknown => " · 提示符未知",
            Self::Idle => "",
            Self::Busy => " · 命令运行中",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Osc133 {
    PromptStart,
    PromptEnd,
    CommandStart,
    CommandEnd { exit: Option<i32> },
}

#[derive(Debug, Clone)]
pub struct ShellPromptTracker {
    pub state: ShellRunState,
    /// Last OSC 133;D exit code, if the hook reported one. Shown in the
    /// status bar; Round 5/5b desktop noted this was previously unreported.
    pub last_exit_code: Option<i32>,
    /// OSC 7 from this session, never the GUI process working directory.
    pub cwd: Option<String>,
    saw_osc: bool,
    pending_command: Option<String>,
    saw_output_after_submit: bool,
    carry: Vec<u8>,
    prompt_capture: Option<Vec<u8>>,
    actual_prompt: Option<String>,
}

impl Default for ShellPromptTracker {
    fn default() -> Self {
        Self {
            state: ShellRunState::Unknown,
            last_exit_code: None,
            cwd: None,
            saw_osc: false,
            pending_command: None,
            saw_output_after_submit: false,
            carry: Vec::new(),
            prompt_capture: None,
            actual_prompt: None,
        }
    }
}

impl ShellPromptTracker {
    pub fn new() -> Self {
        Self::default()
    }

    /// Passthrough Enter or an approved PTY write of a real command.
    pub fn on_user_submit(&mut self, command: &str) {
        let command = command.trim_end();
        if command.is_empty() {
            return;
        }
        self.state = ShellRunState::Busy;
        self.pending_command = Some(command.to_string());
        self.saw_output_after_submit = false;
    }

    pub fn on_pty_bytes(&mut self, bytes: &[u8], plain: &str, alt_screen: bool) -> Vec<Osc133> {
        let marks = self.feed_osc(bytes);
        for mark in &marks {
            match *mark {
                Osc133::CommandStart => {
                    self.saw_osc = true;
                    self.state = ShellRunState::Busy;
                }
                Osc133::PromptStart => {
                    self.saw_osc = true;
                    self.state = ShellRunState::Idle;
                    self.pending_command = None;
                    self.saw_output_after_submit = false;
                }
                Osc133::CommandEnd { exit } => {
                    self.saw_osc = true;
                    if exit.is_some() {
                        self.last_exit_code = exit;
                    }
                    // Official order is D then A. Stay Busy until A.
                }
                Osc133::PromptEnd => {
                    self.saw_osc = true;
                    // Official order is D then A. Stay Busy until A.
                }
            }
        }
        if alt_screen {
            self.state = ShellRunState::Busy;
            return marks;
        }
        if self.saw_osc {
            // Marks are authoritative. Do not let a leftover `mvp$ cmd` line
            // clear Busy, and do not second-guess Idle between A and PS1.
            return marks;
        }
        self.apply_heuristic(bytes, plain);
        marks
    }

    fn apply_heuristic(&mut self, bytes: &[u8], plain: &str) {
        if bytes.iter().any(|&b| b == b'\n' || b == b'\r') {
            self.saw_output_after_submit = true;
        }
        let last = last_nonempty_line(plain);
        if is_bare_fixture_prompt(last) {
            match self.state {
                ShellRunState::Unknown => self.state = ShellRunState::Idle,
                ShellRunState::Busy if self.saw_output_after_submit => {
                    self.state = ShellRunState::Idle;
                    self.pending_command = None;
                }
                ShellRunState::Busy | ShellRunState::Idle => {}
            }
            return;
        }
        if self.state == ShellRunState::Idle && !line_has_prompt_prefix(last) && !last.is_empty() {
            // Primary-buffer TUI (this host's top) or other non-prompt paint.
            self.state = ShellRunState::Busy;
        }
    }

    pub fn blocks_nl_ai(&self) -> bool {
        self.state.blocks_nl_ai()
    }

    /// Gate label plus last OSC 133;D exit code when known.
    pub fn status_suffix(&self) -> String {
        let mut s = self.state.status_suffix().to_string();
        if let Some(code) = self.last_exit_code {
            s.push_str(&format!(" · 上次退出码 {code}"));
        }
        s
    }

    /// Fail-closed gate used at 直通 Enter. Idle is necessary but not
    /// sufficient: the visible last line must still look like the fixture
    /// prompt (bare, or prompt + the current typed line). A leftover
    /// `mvp$ sleep 60` or a primary-buffer top frame does not qualify.
    pub fn may_route_nl(&self, alt_screen: bool, plain: &str, typed: &str) -> bool {
        if alt_screen || self.blocks_nl_ai() {
            return false;
        }
        if self.actual_prompt.is_some() {
            return self.visible_input(plain).is_some_and(|rest| {
                rest.trim_end().is_empty() || typed.trim_end().starts_with(rest.trim_end())
            });
        }
        let last = last_nonempty_line(plain);
        is_bare_fixture_prompt(last) || line_is_prompt_plus(last, typed)
    }

    /// Exact shell-owned PS1 captured between OSC133 A/B, never a username regex.
    /// Rejoin at most eight terminal paint rows for a wrapped prompt/input tail;
    /// the caller still requires trusted Idle, never Busy/Unknown/alt screen.
    pub fn is_bare_prompt(&self, plain: &str) -> bool {
        self.state == ShellRunState::Idle
            && if self.actual_prompt.is_some() {
                self.visible_input(plain)
                    .is_some_and(|rest| rest.is_empty())
            } else {
                is_bare_fixture_prompt(last_nonempty_line(plain))
            }
    }
    pub fn visible_input(&self, plain: &str) -> Option<String> {
        if let Some(prefix) = self.actual_prompt.as_deref() {
            let lines: Vec<_> = plain.trim_end().lines().collect();
            for count in 1..=lines.len().min(8) {
                let tail = lines[lines.len() - count..].concat();
                if let Some(rest) = tail.strip_prefix(prefix) {
                    return Some(rest.strip_prefix(' ').unwrap_or(rest).trim_end().to_owned());
                }
            }
            None
        } else {
            visible_text_after_prompt(plain).map(str::to_owned)
        }
    }
    fn feed_osc(&mut self, bytes: &[u8]) -> Vec<Osc133> {
        if !self.carry.is_empty() {
            let mut buf = std::mem::take(&mut self.carry);
            buf.extend_from_slice(bytes);
            return self.feed_osc_buf(&buf);
        }
        self.feed_osc_buf(bytes)
    }

    fn feed_osc_buf(&mut self, bytes: &[u8]) -> Vec<Osc133> {
        let mut out = Vec::new();
        let mut i = 0;
        while i < bytes.len() {
            if bytes[i] != 0x1b {
                if let Some(capture) = &mut self.prompt_capture {
                    if capture.len() < 16384 {
                        capture.push(bytes[i]);
                    } else {
                        self.prompt_capture = None;
                    }
                }
                i += 1;
                continue;
            }
            if i + 1 >= bytes.len() {
                self.carry = bytes[i..].to_vec();
                break;
            }
            if bytes[i + 1] != b']' {
                if let Some(capture) = &mut self.prompt_capture {
                    capture.push(bytes[i]);
                }
                i += 1;
                continue;
            }
            // OSC starts at i. Look for BEL or ST terminator.
            let rest = &bytes[i + 2..];
            let bel = rest.iter().position(|&b| b == 0x07);
            let st = rest.windows(2).position(|w| w == [0x1b, b'\\']);
            let end = match (bel, st) {
                (Some(a), Some(b)) if a <= b => Some((a, 1)),
                (Some(a), None) => Some((a, 1)),
                (None, Some(b)) => Some((b, 2)),
                _ => None,
            };
            match end {
                None => {
                    self.carry = bytes[i..].to_vec();
                    break;
                }
                Some((rel, term_len)) => {
                    let body = &rest[..rel];
                    if let Some(path) = parse_shell_cwd(body) {
                        self.cwd = Some(path);
                    }
                    if let Some(mark) = parse_osc133_body(body) {
                        match mark {
                            Osc133::PromptStart => {
                                self.prompt_capture = Some(Vec::new());
                                self.actual_prompt = None;
                            }
                            Osc133::PromptEnd => {
                                if let Some(raw) = self.prompt_capture.take() {
                                    let mut vt = VtTerminal::new(4096, 2);
                                    vt.advance(&raw);
                                    let text = vt.snapshot().plain_text().trim_end().to_owned();
                                    if !text.is_empty() && !text.contains('\n') {
                                        self.actual_prompt = Some(text);
                                    }
                                }
                            }
                            _ => {}
                        }
                        out.push(mark);
                    }
                    i += 2 + rel + term_len;
                }
            }
        }
        out
    }
}

fn parse_shell_cwd(body: &[u8]) -> Option<String> {
    let body = std::str::from_utf8(body).ok()?;
    // PowerShell's integration reports its exact native path, including Unicode
    // and spaces. Keep OSC7 support for the POSIX integrations; neither is a GUI cwd.
    let path = if let Some(path) = body.strip_prefix("1337;CurrentDir=") {
        path
    } else {
        let url = body.strip_prefix("7;file://")?;
        &url[url.find('/')?..]
    };
    if path.is_empty() {
        return None;
    }
    if path.len() > 1024 || path.chars().any(char::is_control) {
        return None;
    }
    Some(path.to_owned())
}

fn parse_osc133_body(body: &[u8]) -> Option<Osc133> {
    let s = std::str::from_utf8(body).ok()?;
    let rest = s.strip_prefix("133;")?;
    let mut chars = rest.chars();
    match chars.next()? {
        'A' => Some(Osc133::PromptStart),
        'B' => Some(Osc133::PromptEnd),
        'C' => Some(Osc133::CommandStart),
        'D' => {
            let arg = rest.get(1..).unwrap_or("");
            let exit = arg.trim_start_matches(';').trim().parse::<i32>().ok();
            Some(Osc133::CommandEnd { exit })
        }
        _ => None,
    }
}

pub fn last_nonempty_line(plain: &str) -> &str {
    plain
        .lines()
        .rev()
        .find(|line| !line.trim().is_empty())
        .unwrap_or("")
}

/// A *trusted* idle prompt: the last non-empty line is exactly `mvp$`
/// (optional surrounding whitespace). `mvp$ sleep 60` is not idle.
pub fn is_bare_fixture_prompt(line: &str) -> bool {
    line.trim() == FIXTURE_PROMPT
}

pub fn is_trusted_idle_prompt(plain: &str) -> bool {
    is_bare_fixture_prompt(last_nonempty_line(plain))
}

pub fn line_has_prompt_prefix(line: &str) -> bool {
    let line = line.trim_start();
    line == FIXTURE_PROMPT || line.starts_with("mvp$ ") || line.starts_with("mvp$")
}

pub fn line_is_prompt_plus(line: &str, typed: &str) -> bool {
    let line = line.trim_end();
    let typed = typed.trim_end();
    if is_bare_fixture_prompt(line) {
        return true;
    }
    for prefix in ["mvp$ ", "mvp$"] {
        if let Some(rest) = line.strip_prefix(prefix) {
            if rest == typed || rest.trim_end() == typed {
                return true;
            }
        }
    }
    false
}

/// Text after `mvp$` on the last non-empty screen line, if any.
/// Used to recover the 直通 line buffer when paste updated the PTY but
/// `typed_line` was empty or drifted (the GUI Enter path must see the
/// same characters bash would execute).
pub fn visible_text_after_prompt(plain: &str) -> Option<&str> {
    let last = last_nonempty_line(plain).trim_end();
    for prefix in ["mvp$ ", "mvp$"] {
        if let Some(rest) = last.strip_prefix(prefix) {
            let rest = rest.trim_end();
            if !rest.is_empty() {
                return Some(rest);
            }
        }
    }
    None
}

/// Line used at 直通 Enter. Prefer `typed_line` when it matches the
/// visible prompt line. If the in-memory buffer is empty or disagrees
/// only by trailing whitespace / cell padding after a bracketed paste,
/// recover the visible remainder. Callers must still fail closed on
/// Busy / TUI / alt-screen via `may_route_nl`.
pub fn effective_typed_line<'a>(typed: &'a str, plain: &'a str) -> Cow<'a, str> {
    let typed_trim = typed.trim_end();
    let last = last_nonempty_line(plain);
    if !typed_trim.is_empty() && line_is_prompt_plus(last, typed_trim) {
        return Cow::Borrowed(typed_trim);
    }
    if let Some(visible) = visible_text_after_prompt(plain) {
        if typed_trim.is_empty() {
            return Cow::Borrowed(visible);
        }
        let compact_typed: String = typed_trim.chars().filter(|c| !c.is_whitespace()).collect();
        let compact_vis: String = visible.chars().filter(|c| !c.is_whitespace()).collect();
        if compact_typed == compact_vis
            || visible == typed_trim
            || visible.ends_with(typed_trim)
            || typed_trim.ends_with(visible)
        {
            return Cow::Borrowed(visible);
        }
    }
    Cow::Borrowed(typed_trim)
}

/// Actual editable line shared by Enter routing and persistent submitted-command history.
/// Preserves the existing echo-lag rule; no disk/readline-dotfile discovery.
pub fn input_line_at_pty<'a>(
    tracker: &ShellPromptTracker,
    plain: &'a str,
    typed_line: &'a str,
) -> Cow<'a, str> {
    let actual = tracker.visible_input(plain);
    if tracker.actual_prompt.is_some() {
        match actual {
            // Readline echo can lag behind the known clipboard/keyboard buffer.
            // Empty/partial echo is not permission to truncate that real input.
            Some(visible)
                if !typed_line.trim_end().is_empty()
                    && typed_line.trim_end().starts_with(visible.trim_end()) =>
            {
                Cow::Borrowed(typed_line.trim_end())
            }
            Some(visible) if !visible.is_empty() => Cow::Owned(visible),
            _ => Cow::Borrowed(typed_line.trim_end()),
        }
    } else {
        effective_typed_line(typed_line, plain)
    }
}

/// The same decision `handle_terminal_input` makes on `\r` / `\n`.
/// Live fixture tests must call this with a real VT snapshot, not a
/// hand-built `mvp$ …` string, and not with an empty context.
pub fn decide_passthrough_enter_at_pty(
    tracker: &ShellPromptTracker,
    alt_screen: bool,
    plain: &str,
    typed_line: &str,
    line_reliable: bool,
    agent_executing: bool,
    awaiting_approval: bool,
) -> PassthroughDecision {
    let line = input_line_at_pty(tracker, plain, typed_line);
    let command_running = !tracker.may_route_nl(alt_screen, plain, line.as_ref());
    decide_passthrough_enter(&DecideContext {
        passthrough_ai_enter_enabled: true,
        alt_screen,
        reverse_search: false,
        agent_executing,
        user_typing: false,
        command_running,
        awaiting_approval,
        line_reliable,
        line: line.into_owned(),
    })
}

/// Shared reproduction used by `cargo test` and `--self-test`.
/// Drives a live fixture PTY: sleep stays Busy (NL Enter must not route),
/// this host's primary-buffer `top` stays Busy without 1049, and a restored
/// bare prompt may route again.
pub async fn exercise_fixture_busy_gate(link: &SshLink) -> Result<()> {
    let mut vt = VtTerminal::new(80, 24);
    let mut tracker = ShellPromptTracker::new();
    pump_until(
        link,
        &mut vt,
        &mut tracker,
        Duration::from_secs(8),
        |vt, t| {
            t.state == ShellRunState::Idle
                && t.may_route_nl(false, &vt.snapshot().plain_text(), "帮我看一下磁盘")
        },
    )
    .await
    .map_err(|e| anyhow::anyhow!("waiting for first trusted prompt: {e}"))?;
    anyhow::ensure!(
        tracker.may_route_nl(false, &vt.snapshot().plain_text(), "帮我看一下磁盘"),
        "idle trusted prompt should allow NL routing, text={:?} state={:?}",
        vt.snapshot().plain_text(),
        tracker.state
    );

    // --- sleep: the round-5 GUI failure (NL Enter during sleep → 待确认) ---
    tracker.on_user_submit("sleep 2");
    link.write(b"sleep 2\n")?;
    pump_until(
        link,
        &mut vt,
        &mut tracker,
        Duration::from_secs(3),
        |_, t| t.state == ShellRunState::Busy,
    )
    .await
    .map_err(|e| anyhow::anyhow!("sleep should enter Busy: {e}"))?;
    // Mid-sleep: even if the last line still contains `mvp$`, do not route.
    tokio::time::sleep(Duration::from_millis(400)).await;
    let _ = pump_once(link, &mut vt, &mut tracker).await;
    anyhow::ensure!(
        tracker.state == ShellRunState::Busy,
        "sleep must stay Busy while running, state={:?} text={:?}",
        tracker.state,
        vt.snapshot().plain_text()
    );
    anyhow::ensure!(
        !tracker.may_route_nl(false, &vt.snapshot().plain_text(), "帮我看一下磁盘"),
        "NL Enter must not route to AI during sleep, text={:?}",
        vt.snapshot().plain_text()
    );
    let mid = DecideContext {
        passthrough_ai_enter_enabled: true,
        line_reliable: true,
        line: "帮我看一下磁盘".into(),
        command_running: !tracker.may_route_nl(
            false,
            &vt.snapshot().plain_text(),
            "帮我看一下磁盘",
        ),
        ..DecideContext::default()
    };
    anyhow::ensure!(
        decide_passthrough_enter(&mid) == PassthroughDecision::Passthrough,
        "decidePassthroughEnter must passthrough during sleep"
    );
    pump_until(
        link,
        &mut vt,
        &mut tracker,
        Duration::from_secs(6),
        |vt, t| {
            t.state == ShellRunState::Idle
                && t.may_route_nl(false, &vt.snapshot().plain_text(), "帮我看一下磁盘")
        },
    )
    .await
    .map_err(|e| anyhow::anyhow!("prompt should return after sleep: {e}"))?;
    anyhow::ensure!(
        tracker.saw_osc,
        "live fixture must load the OSC 133 hook (bash --norc+--rcfile was ignoring it)"
    );
    anyhow::ensure!(
        tracker.last_exit_code == Some(0),
        "sleep should end with OSC 133 D;0, got {:?} suffix={} text={:?}",
        tracker.last_exit_code,
        tracker.status_suffix(),
        vt.snapshot().plain_text()
    );
    anyhow::ensure!(
        tracker.status_suffix().contains("上次退出码 0"),
        "status suffix should show exit code, got {}",
        tracker.status_suffix()
    );
    anyhow::ensure!(
        tracker.may_route_nl(false, &vt.snapshot().plain_text(), "帮我看一下磁盘"),
        "NL routing returns only after a trusted prompt, text={:?}",
        vt.snapshot().plain_text()
    );
    let idle = DecideContext {
        passthrough_ai_enter_enabled: true,
        line_reliable: true,
        line: "帮我看一下磁盘".into(),
        command_running: !tracker.may_route_nl(
            false,
            &vt.snapshot().plain_text(),
            "帮我看一下磁盘",
        ),
        ..DecideContext::default()
    };
    anyhow::ensure!(
        matches!(
            decide_passthrough_enter(&idle),
            PassthroughDecision::RouteAi { .. }
        ),
        "interactive routing must still work at a trusted idle prompt"
    );

    // --- top: this host paints the primary buffer, no CSI 1049 ---
    tracker.on_user_submit("top");
    link.write(b"top\n")?;
    pump_until(
        link,
        &mut vt,
        &mut tracker,
        Duration::from_secs(8),
        |vt, t| {
            let text = vt.snapshot().plain_text();
            t.state == ShellRunState::Busy
                && (text.contains("top")
                    || text.contains("PID")
                    || text.contains("Tasks")
                    || text.contains("load"))
        },
    )
    .await
    .map_err(|e| anyhow::anyhow!("top should start on the fixture PTY: {e}"))?;
    anyhow::ensure!(
        !vt.snapshot().alt_screen,
        "this host's top must not be assumed to use 1049; alt_screen={}",
        vt.snapshot().alt_screen
    );
    anyhow::ensure!(
        tracker.state == ShellRunState::Busy,
        "primary-buffer top must be Busy without relying on alt_screen, state={:?} text={:?}",
        tracker.state,
        vt.snapshot().plain_text()
    );
    anyhow::ensure!(
        !tracker.may_route_nl(
            vt.snapshot().alt_screen,
            &vt.snapshot().plain_text(),
            "帮我看一下磁盘"
        ),
        "NL Enter must not route to AI during primary-buffer top, text={:?}",
        vt.snapshot().plain_text()
    );
    let top_ctx = DecideContext {
        passthrough_ai_enter_enabled: true,
        alt_screen: vt.snapshot().alt_screen,
        line_reliable: true,
        line: "帮我看一下磁盘".into(),
        command_running: !tracker.may_route_nl(
            vt.snapshot().alt_screen,
            &vt.snapshot().plain_text(),
            "帮我看一下磁盘",
        ),
        ..DecideContext::default()
    };
    anyhow::ensure!(
        decide_passthrough_enter(&top_ctx) == PassthroughDecision::Passthrough,
        "decidePassthroughEnter must passthrough during top"
    );
    // Give procps top a moment to enter raw input, then send `q`.
    // If this PTY does not deliver `q` (no job control, etc.), Ctrl+C
    // still ends the process so we can observe the restored prompt.
    tokio::time::sleep(Duration::from_millis(300)).await;
    link.write(b"q")?;
    let q_ok = pump_until(
        link,
        &mut vt,
        &mut tracker,
        Duration::from_secs(2),
        |vt, t| {
            t.state == ShellRunState::Idle
                && t.may_route_nl(false, &vt.snapshot().plain_text(), "帮我列出文件")
        },
    )
    .await
    .is_ok();
    if !q_ok {
        link.write(&[0x03])?;
        let recovered = pump_until(
            link,
            &mut vt,
            &mut tracker,
            Duration::from_secs(3),
            |vt, t| {
                t.state == ShellRunState::Idle
                    && t.may_route_nl(false, &vt.snapshot().plain_text(), "帮我列出文件")
            },
        )
        .await
        .is_ok();
        if !recovered {
            // A second INT and a longer wait: this host's top can ignore the
            // first q/Ctrl+C in a busy fixture PTY.
            link.write(&[0x03])?;
            pump_until(
                link,
                &mut vt,
                &mut tracker,
                Duration::from_secs(8),
                |vt, t| {
                    t.state == ShellRunState::Idle
                        && t.may_route_nl(false, &vt.snapshot().plain_text(), "帮我列出文件")
                },
            )
            .await
            .map_err(|e| anyhow::anyhow!("prompt should return after top q or Ctrl+C: {e}"))?;
        }
    }
    anyhow::ensure!(
        tracker.may_route_nl(false, &vt.snapshot().plain_text(), "帮我列出文件"),
        "trusted prompt after top should allow NL routing again, text={:?}",
        vt.snapshot().plain_text()
    );
    Ok(())
}

pub(crate) async fn pump_until(
    link: &SshLink,
    vt: &mut VtTerminal,
    tracker: &mut ShellPromptTracker,
    timeout: Duration,
    mut pred: impl FnMut(&VtTerminal, &ShellPromptTracker) -> bool,
) -> Result<()> {
    let deadline = Instant::now() + timeout;
    loop {
        if pred(vt, tracker) {
            return Ok(());
        }
        let left = deadline.saturating_duration_since(Instant::now());
        if left.is_zero() {
            bail!(
                "timeout state={:?} alt={} text={:?}",
                tracker.state,
                vt.snapshot().alt_screen,
                vt.snapshot().plain_text()
            );
        }
        match tokio::time::timeout(left, link.recv()).await {
            Ok(Some(SshLinkEvent::Data(bytes))) => {
                vt.advance(&bytes);
                let snap = vt.snapshot();
                tracker.on_pty_bytes(&bytes, &snap.plain_text(), snap.alt_screen);
            }
            Ok(Some(SshLinkEvent::Error(err))) => bail!("ssh error: {err}"),
            Ok(Some(SshLinkEvent::Disconnected | SshLinkEvent::Exit(_))) => {
                bail!(
                    "session ended state={:?} text={:?}",
                    tracker.state,
                    vt.snapshot().plain_text()
                );
            }
            Ok(Some(_)) => {}
            Ok(None) => bail!("ssh channel closed"),
            Err(_) => {
                if pred(vt, tracker) {
                    return Ok(());
                }
                bail!(
                    "timeout state={:?} alt={} text={:?}",
                    tracker.state,
                    vt.snapshot().alt_screen,
                    vt.snapshot().plain_text()
                );
            }
        }
    }
}

async fn pump_once(
    link: &SshLink,
    vt: &mut VtTerminal,
    tracker: &mut ShellPromptTracker,
) -> Result<()> {
    let deadline = Instant::now() + Duration::from_millis(200);
    while Instant::now() < deadline {
        match tokio::time::timeout(Duration::from_millis(50), link.recv()).await {
            Ok(Some(SshLinkEvent::Data(bytes))) => {
                vt.advance(&bytes);
                let snap = vt.snapshot();
                tracker.on_pty_bytes(&bytes, &snap.plain_text(), snap.alt_screen);
            }
            Ok(Some(SshLinkEvent::Error(err))) => bail!("ssh error: {err}"),
            _ => break,
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn nl_ctx(running: bool, line: &str) -> DecideContext {
        DecideContext {
            passthrough_ai_enter_enabled: true,
            line_reliable: true,
            command_running: running,
            line: line.into(),
            ..DecideContext::default()
        }
    }

    #[test]
    fn cwd_is_unknown_until_this_sessions_complete_osc7_and_is_not_a_gui_path() {
        let mut tracker = ShellPromptTracker::new();
        assert!(tracker.cwd.is_none());
        tracker.on_pty_bytes(b"\x1b]7;file://omnipanel-fixture/tmp/", "", false);
        assert!(tracker.cwd.is_none());
        tracker.on_pty_bytes("工作目录\x07\x1b]133;A\x07".as_bytes(), "mvp$ ", false);
        assert_eq!(tracker.cwd.as_deref(), Some("/tmp/工作目录"));
        assert_eq!(tracker.state, ShellRunState::Idle);
        assert!(parse_shell_cwd(b"7;file://hostname/tmp/a\nb").is_none());
        let independent = ShellPromptTracker::new();
        assert!(independent.cwd.is_none());
    }

    #[test]
    fn bare_prompt_is_trusted_idle_but_command_line_is_not() {
        assert!(is_trusted_idle_prompt("mvp$ "));
        assert!(is_trusted_idle_prompt("welcome\nmvp$"));
        assert!(is_bare_fixture_prompt("  mvp$  "));
        // This is the round-5 GUI root cause: the loose contains("mvp$")
        // treated the still-visible command entry line as idle mid-sleep.
        assert!(!is_trusted_idle_prompt("mvp$ sleep 60"));
        assert!(!is_trusted_idle_prompt("mvp$ sleep 60\n"));
        assert!(!is_bare_fixture_prompt("mvp$ top"));
        assert!(!is_trusted_idle_prompt(""));
    }

    #[test]
    fn unknown_and_busy_do_not_route_nl() {
        let mut t = ShellPromptTracker::new();
        assert_eq!(t.state, ShellRunState::Unknown);
        assert!(!t.may_route_nl(false, "", "帮我看一下磁盘"));
        assert_eq!(
            decide_passthrough_enter(&nl_ctx(t.blocks_nl_ai(), "帮我看一下磁盘")),
            PassthroughDecision::Passthrough
        );

        t.on_pty_bytes(b"mvp$ ", "mvp$ ", false);
        assert_eq!(t.state, ShellRunState::Idle);
        assert!(t.may_route_nl(false, "mvp$ ", "帮我看一下磁盘"));
        assert!(matches!(
            decide_passthrough_enter(&nl_ctx(
                !t.may_route_nl(false, "mvp$ ", "帮我看一下磁盘"),
                "帮我看一下磁盘"
            )),
            PassthroughDecision::RouteAi { .. }
        ));
    }

    #[test]
    fn sleep_echo_line_must_not_clear_busy() {
        let mut t = ShellPromptTracker::new();
        t.on_pty_bytes(b"mvp$ ", "mvp$ ", false);
        t.on_user_submit("sleep 60");
        // Echo of the command leaves the prompt visible on the same line.
        t.on_pty_bytes(b"sleep 60\r\n", "mvp$ sleep 60\n", false);
        assert_eq!(t.state, ShellRunState::Busy, "must stay Busy after echo");
        assert!(!t.may_route_nl(false, "mvp$ sleep 60\n", "帮我看一下磁盘"));
        assert_eq!(
            decide_passthrough_enter(&nl_ctx(
                !t.may_route_nl(false, "mvp$ sleep 60\n", "帮我看一下磁盘"),
                "帮我看一下磁盘"
            )),
            PassthroughDecision::Passthrough
        );
        // A later bare prompt is trusted again.
        t.on_pty_bytes(b"mvp$ ", "mvp$ sleep 60\nmvp$ ", false);
        assert_eq!(t.state, ShellRunState::Idle);
        assert!(t.may_route_nl(false, "mvp$ sleep 60\nmvp$ ", "帮我看一下磁盘"));
    }

    #[test]
    fn osc133_c_then_a_is_authoritative() {
        let mut t = ShellPromptTracker::new();
        t.on_pty_bytes(b"\x1b]133;A\x07mvp$ ", "mvp$ ", false);
        assert!(t.saw_osc);
        assert_eq!(t.state, ShellRunState::Idle);
        t.on_pty_bytes(b"\x1b]133;C\x07", "mvp$ sleep 60", false);
        assert_eq!(t.state, ShellRunState::Busy);
        // Heuristic must not clear Busy just because the line contains mvp$.
        t.on_pty_bytes(b"sleep 60\r\n", "mvp$ sleep 60\n", false);
        assert_eq!(t.state, ShellRunState::Busy);
        t.on_pty_bytes(b"\x1b]133;D;0\x07", "mvp$ sleep 60\n", false);
        assert_eq!(
            t.state,
            ShellRunState::Busy,
            "D alone is not a trusted prompt"
        );
        t.on_pty_bytes(b"\x1b]133;A\x07mvp$ ", "mvp$ sleep 60\nmvp$ ", false);
        assert_eq!(t.state, ShellRunState::Idle);
    }

    #[test]
    fn osc133_may_arrive_split_across_reads() {
        let mut t = ShellPromptTracker::new();
        t.on_pty_bytes(b"\x1b]133;", "", false);
        assert_eq!(t.state, ShellRunState::Unknown);
        t.on_pty_bytes(b"A\x07mvp$ ", "mvp$ ", false);
        assert_eq!(t.state, ShellRunState::Idle);
        t.on_pty_bytes(b"\x1b]133;C", "", false);
        t.on_pty_bytes(b"\x07", "", false);
        assert_eq!(t.state, ShellRunState::Busy);
    }

    #[test]
    fn primary_buffer_top_without_1049_is_busy() {
        let mut t = ShellPromptTracker::new();
        t.on_pty_bytes(b"mvp$ ", "mvp$ ", false);
        t.on_user_submit("top");
        t.on_pty_bytes(b"top\r\n", "mvp$ top\n", false);
        assert_eq!(t.state, ShellRunState::Busy);
        let mut vt = VtTerminal::new(80, 25);
        vt.advance(b"mvp$ top\r\n");
        vt.advance(b"\x1b[H\x1b[2J");
        vt.advance(
            b"Tasks: 3 total, 1 running\r\n  PID USER  %CPU  COMMAND\r\n  123 box   1.0  top\r\n",
        );
        let snap = vt.snapshot();
        assert!(!snap.alt_screen, "top path under test does not use 1049");
        t.on_pty_bytes(
            b"\x1b[H\x1b[2JTasks: 3 total",
            &snap.plain_text(),
            snap.alt_screen,
        );
        assert_eq!(t.state, ShellRunState::Busy);
        assert!(!t.may_route_nl(snap.alt_screen, &snap.plain_text(), "帮我看一下磁盘"));
        // Official-style exit trailer: cursor to last row, then PS1.
        vt.advance(b"\x1b[?1l\x1b>\x1b[25;1H\r\n\x1b[?12l\x1b[?25h\x1b[Kmvp$ ");
        let after = vt.snapshot();
        assert!(!after.alt_screen);
        t.on_pty_bytes(b"mvp$ ", &after.plain_text(), after.alt_screen);
        assert_eq!(t.state, ShellRunState::Idle);
        assert!(t.may_route_nl(false, &after.plain_text(), "帮我列出文件"));
        assert!(after.plain_text().contains("PID USER") || after.plain_text().contains("top"));
    }

    #[test]
    fn osc133_d_exit_code_is_surfaced_after_idle() {
        let mut t = ShellPromptTracker::new();
        t.on_pty_bytes(b"\x1b]133;A\x07mvp$ ", "mvp$ ", false);
        assert_eq!(t.status_suffix(), "");
        t.on_user_submit("false");
        t.on_pty_bytes(b"\x1b]133;C\x07", "mvp$ false", false);
        t.on_pty_bytes(b"\x1b]133;D;1\x07", "mvp$ false\n", false);
        assert_eq!(t.last_exit_code, Some(1));
        assert_eq!(t.state, ShellRunState::Busy);
        assert!(
            t.status_suffix().contains("上次退出码 1"),
            "{}",
            t.status_suffix()
        );
        t.on_pty_bytes(b"\x1b]133;A\x07mvp$ ", "mvp$ false\nmvp$ ", false);
        assert_eq!(t.state, ShellRunState::Idle);
        assert_eq!(t.last_exit_code, Some(1));
        assert_eq!(t.status_suffix(), " · 上次退出码 1");
    }

    #[test]
    fn prompt_plus_typed_line_still_routes_when_idle() {
        let mut t = ShellPromptTracker::new();
        t.on_pty_bytes(b"mvp$ ", "mvp$ ", false);
        let plain = "mvp$ 帮我列出文件";
        assert!(t.may_route_nl(false, plain, "帮我列出文件"));
        assert!(matches!(
            decide_passthrough_enter(&nl_ctx(
                !t.may_route_nl(false, plain, "帮我列出文件"),
                "帮我列出文件"
            )),
            PassthroughDecision::RouteAi { .. }
        ));
    }

    #[test]
    fn empty_typed_line_recovers_visible_cjk_prompt_and_routes() {
        let mut t = ShellPromptTracker::new();
        t.on_pty_bytes(b"\x1b]133;A\x07mvp$ ", "mvp$ ", false);
        let plain = "mvp$ 请连续执行两条夹具命令";
        // This is the GUI-red path: paste is on the screen, typed_line empty.
        assert_eq!(
            effective_typed_line("", plain).as_ref(),
            "请连续执行两条夹具命令"
        );
        assert!(t.may_route_nl(false, plain, effective_typed_line("", plain).as_ref()));
        assert!(matches!(
            decide_passthrough_enter_at_pty(&t, false, plain, "", true, false, false),
            PassthroughDecision::RouteAi { query } if query == "请连续执行两条夹具命令"
        ));
        assert!(matches!(
            decide_passthrough_enter_at_pty(
                &t,
                false,
                plain,
                "请连续执行两条夹具命令\n",
                true,
                false,
                false
            ),
            PassthroughDecision::RouteAi { query } if query == "请连续执行两条夹具命令"
        ));
    }

    #[test]
    fn busy_and_alt_screen_still_block_recovered_line() {
        let mut t = ShellPromptTracker::new();
        t.on_pty_bytes(b"\x1b]133;A\x07mvp$ ", "mvp$ ", false);
        t.on_user_submit("sleep 60");
        t.on_pty_bytes(b"\x1b]133;C\x07", "mvp$ sleep 60", false);
        let plain = "mvp$ 请连续执行两条夹具命令";
        assert!(matches!(
            decide_passthrough_enter_at_pty(&t, false, plain, "", true, false, false),
            PassthroughDecision::Passthrough
        ));
        let mut idle = ShellPromptTracker::new();
        idle.on_pty_bytes(b"\x1b]133;A\x07mvp$ ", "mvp$ ", false);
        assert!(matches!(
            decide_passthrough_enter_at_pty(
                &idle,
                true,
                plain,
                "请连续执行两条夹具命令",
                true,
                false,
                false
            ),
            PassthroughDecision::Passthrough
        ));
    }

    #[cfg(unix)]
    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn live_fixture_sleep_and_primary_top_block_nl_ai() {
        let fx = crate::start_local_ssh_fixture()
            .await
            .expect("start fixture");
        let cfg = omnipanel_ssh::SshConfig {
            host: fx.host.clone(),
            port: fx.port,
            user: fx.user.clone(),
            auth: omnipanel_ssh::SshAuth::Password {
                password: fx.password.clone(),
            },
            public_ip: None,
        };
        let link = crate::connect_local_session(cfg, 80, 24)
            .await
            .expect("connect fixture");
        exercise_fixture_busy_gate(&link)
            .await
            .expect("busy gate reproduction");
        link.disconnect().await;
        fx.shutdown();
    }

    #[cfg(unix)]
    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn live_fixture_false_reports_osc133_exit_code() {
        let fx = crate::start_local_ssh_fixture()
            .await
            .expect("start fixture");
        let cfg = omnipanel_ssh::SshConfig {
            host: fx.host.clone(),
            port: fx.port,
            user: fx.user.clone(),
            auth: omnipanel_ssh::SshAuth::Password {
                password: fx.password.clone(),
            },
            public_ip: None,
        };
        let link = crate::connect_local_session(cfg, 80, 24)
            .await
            .expect("connect fixture");
        let mut vt = crate::VtTerminal::new(80, 24);
        let mut tracker = ShellPromptTracker::new();
        let mut raw = Vec::new();
        let deadline = std::time::Instant::now() + Duration::from_secs(8);
        while std::time::Instant::now() < deadline && tracker.state != ShellRunState::Idle {
            match tokio::time::timeout(Duration::from_millis(200), link.recv()).await {
                Ok(Some(crate::SshLinkEvent::Data(bytes))) => {
                    raw.extend_from_slice(&bytes);
                    vt.advance(&bytes);
                    let snap = vt.snapshot();
                    tracker.on_pty_bytes(&bytes, &snap.plain_text(), snap.alt_screen);
                }
                _ => {}
            }
        }
        let osc_hits = osc_dump(&raw);
        eprintln!(
            "after first prompt saw_osc={} last_exit={:?} state={:?} osc={osc_hits:?} text={:?}",
            tracker.saw_osc,
            tracker.last_exit_code,
            tracker.state,
            vt.snapshot().plain_text()
        );
        tracker.on_user_submit("false");
        link.write(b"false\n").expect("write false");
        let deadline = std::time::Instant::now() + Duration::from_secs(5);
        let mut after = Vec::new();
        while std::time::Instant::now() < deadline {
            match tokio::time::timeout(Duration::from_millis(200), link.recv()).await {
                Ok(Some(crate::SshLinkEvent::Data(bytes))) => {
                    after.extend_from_slice(&bytes);
                    raw.extend_from_slice(&bytes);
                    vt.advance(&bytes);
                    let snap = vt.snapshot();
                    tracker.on_pty_bytes(&bytes, &snap.plain_text(), snap.alt_screen);
                }
                _ => {}
            }
            if tracker.state == ShellRunState::Idle && tracker.last_exit_code.is_some() {
                break;
            }
        }
        let osc_hits = osc_dump(&after);
        eprintln!(
            "after false saw_osc={} last_exit={:?} state={:?} suffix={:?} osc={osc_hits:?} text={:?}",
            tracker.saw_osc,
            tracker.last_exit_code,
            tracker.state,
            tracker.status_suffix(),
            vt.snapshot().plain_text()
        );
        link.disconnect().await;
        fx.shutdown();
        assert!(
            tracker.last_exit_code == Some(1),
            "live fixture false should report OSC 133 D exit 1, got {:?} suffix={} osc={osc_hits:?}",
            tracker.last_exit_code,
            tracker.status_suffix()
        );
        assert!(
            tracker.status_suffix().contains("上次退出码 1"),
            "{}",
            tracker.status_suffix()
        );
    }

    fn osc_dump(bytes: &[u8]) -> Vec<String> {
        let mut out = Vec::new();
        let mut i = 0;
        while i + 2 < bytes.len() {
            if bytes[i] == 0x1b && bytes[i + 1] == b']' {
                let rest = &bytes[i + 2..];
                let bel = rest.iter().position(|&b| b == 0x07);
                let st = rest.windows(2).position(|w| w == [0x1b, b'\\']);
                let end = match (bel, st) {
                    (Some(a), Some(b)) if a <= b => Some((a, 1)),
                    (Some(a), None) => Some((a, 1)),
                    (None, Some(b)) => Some((b, 2)),
                    _ => None,
                };
                if let Some((rel, term)) = end {
                    out.push(String::from_utf8_lossy(&rest[..rel]).into_owned());
                    i += 2 + rel + term;
                    continue;
                }
            }
            i += 1;
        }
        out
    }
}

#[cfg(test)]
mod colored_prompt_tests {
    use super::*;
    #[test]
    fn exact_fragmented_colored_ps1_is_shell_owned_wrappable_and_fail_closed() {
        let raw=b"\x1b]7;file://unit-host/tmp/unit-dir\x07\x1b]133;A\x07\x1b[32mactual-user@actual-host\x1b[0m:\x1b[34m/tmp/unit-dir\x1b[0m$ \x1b]133;B\x07";
        let mut vt = VtTerminal::new(34, 16);
        let mut gate = ShellPromptTracker::new();
        for b in raw {
            vt.advance(&[*b]);
            gate.on_pty_bytes(&[*b], &vt.snapshot().plain_text(), false);
        }
        assert_eq!(
            gate.actual_prompt.as_deref(),
            Some("actual-user@actual-host:/tmp/unit-dir$")
        );
        assert_eq!(gate.cwd.as_deref(), Some("/tmp/unit-dir"));
        assert!(gate.may_route_nl(false, &vt.snapshot().plain_text(), ""));
        let query = "请连续执行两条夹具命令";
        vt.advance("请连续".as_bytes());
        assert!(
            matches!(decide_passthrough_enter_at_pty(&gate,false,&vt.snapshot().plain_text(),query,true,false,false),PassthroughDecision::RouteAi{query:q} if q==query),
            "partial PTY echo must not truncate 11 real input chars"
        );
        vt.advance("执行两条夹具命令".as_bytes());
        assert_eq!(
            gate.visible_input(&vt.snapshot().plain_text()).as_deref(),
            Some(query)
        );
        assert!(
            matches!(decide_passthrough_enter_at_pty(&gate,false,&vt.snapshot().plain_text(),query,true,false,false),PassthroughDecision::RouteAi{query:q} if q==query)
        );
        let snapshot = vt.snapshot();
        let first = snapshot
            .cells
            .iter()
            .flatten()
            .find(|c| c.ch == 'a')
            .unwrap();
        assert_eq!(first.fg, crate::vt::ANSI_16[2]);
        let input = snapshot
            .cells
            .iter()
            .flatten()
            .find(|c| c.ch == '请')
            .unwrap();
        assert_eq!(
            input.fg,
            crate::vt::DEFAULT_FG,
            "PS1 reset must not tint input"
        );
        gate.on_user_submit("sleep 60");
        assert!(!gate.may_route_nl(false, &vt.snapshot().plain_text(), query));
        assert!(!gate.may_route_nl(true, &vt.snapshot().plain_text(), query));
        assert!(!ShellPromptTracker::new().may_route_nl(false, &vt.snapshot().plain_text(), query));
        gate.on_pty_bytes(b"\x1b]133;D;7\x07", &vt.snapshot().plain_text(), false);
        assert_eq!(gate.last_exit_code, Some(7));
        assert!(gate.blocks_nl_ai());
        assert!(include_str!("../resources/fixture-shell-osc133.bash").contains(r"\u@\h"));
    }
}


#[cfg(test)]
mod powershell_protocol_tests {
    use super::*;

    #[test]
    fn powershell_protocol_unicode_cwd_ready_busy_and_new_session() {
        let mut vt = VtTerminal::new(100, 20);
        let mut tracker = ShellPromptTracker::new();
        assert!(!tracker.may_route_nl(false, "PS C:\\native>", "帮我解释输出"));
        let stream = "\x1b]133;A\x07\x1b]1337;CurrentDir=C:\\测试 files\x07PS C:\\测试 files> \x1b]133;B\x07";
        for bytes in stream.as_bytes().chunks(2) {
            vt.advance(bytes);
            tracker.on_pty_bytes(bytes, &vt.snapshot().plain_text(), false);
        }
        assert_eq!(tracker.cwd.as_deref(), Some("C:\\测试 files"));
        let plain = vt.snapshot().plain_text();
        assert!(tracker.is_bare_prompt(&plain));
        assert!(matches!(decide_passthrough_enter_at_pty(&tracker, false, &plain, "帮我解释输出", true, false, false), PassthroughDecision::RouteAi { .. }));
        tracker.on_user_submit("Start-Sleep 10");
        assert!(matches!(decide_passthrough_enter_at_pty(&tracker, false, &plain, "帮我解释输出", true, false, false), PassthroughDecision::Passthrough));
        let ready = "\r\n\x1b]133;D;130\x07\x1b]133;A\x07\x1b]1337;CurrentDir=C:\\next dir\x07PS C:\\next dir> \x1b]133;B\x07";
        vt.advance(ready.as_bytes());
        tracker.on_pty_bytes(ready.as_bytes(), &vt.snapshot().plain_text(), false);
        assert_eq!(tracker.last_exit_code, Some(130));
        assert_eq!(tracker.cwd.as_deref(), Some("C:\\next dir"));
        assert!(tracker.is_bare_prompt(&vt.snapshot().plain_text()));
        assert!(!tracker.may_route_nl(true, &vt.snapshot().plain_text(), "帮我解释输出"));
        let fresh = ShellPromptTracker::new();
        assert!(fresh.cwd.is_none());
        assert!(!fresh.may_route_nl(false, &vt.snapshot().plain_text(), "帮我解释输出"));
    }

    #[test]
    fn legacy_powershell_a_without_b_is_not_trusted_even_when_idle() {
        let mut vt = VtTerminal::new(100, 20);
        let mut tracker = ShellPromptTracker::new();
        let legacy = b"\x1b]133;A\x07PS C:\\native> ";
        vt.advance(legacy);
        tracker.on_pty_bytes(legacy, &vt.snapshot().plain_text(), false);
        assert_eq!(tracker.state, ShellRunState::Idle);
        assert!(!tracker.may_route_nl(false, &vt.snapshot().plain_text(), "how does this work?"));
    }

    #[test]
    fn powershell_script_uses_closed_prompt_and_safe_startup_guard() {
        let script = include_str!("../resources/native-shell-integration/powershell.ps1");
        assert!(script.contains("133;B"), "Windows prompt must close its real text with OSC133 B");
        assert!(script.contains("OMNIPANEL_NATIVE_SAFE_STARTUP"));
        assert!(script.contains("-HistorySaveStyle SaveNothing"));
        assert!(script.contains("-HistorySavePath"));
    }
}

#[cfg(test)]
mod powershell_line_clear_regression {
    #[test]
    fn powershell_ctrl_u_matches_native_ai_clear_contract() {
        let script=include_str!("../resources/native-shell-integration/powershell.ps1");
        assert!(script.contains("Set-PSReadLineKeyHandler -Chord Ctrl+u -Function RevertLine"),"native sends Ctrl-U before AI; default Windows PSReadLine inserts ^U instead of clearing");
    }
}

#[cfg(test)]
mod powershell_command_start_regression {
    #[test]
    fn real_readline_enter_emits_c_before_accepting_command() {
        let s=include_str!("../resources/native-shell-integration/powershell.ps1");
        assert!(s.contains("-Chord Enter -ScriptBlock"));
        assert!(s.contains("133;C") && s.contains("PSConsoleReadLine]::AcceptLine()"));
    }
}
