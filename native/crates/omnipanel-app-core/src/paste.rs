//! Encode clipboard text for a PTY paste.
//!
//! Honors the terminal's DEC 2004 (bracketed paste) mode: when enabled, wrap
//! with CSI 200~ / 201~ so bash/readline inserts the block without executing
//! newlines. When disabled, the bytes are sent as-is (newlines become CR);
//! the GUI must still not treat those CR as a 直通 Enter that routes to AI.
//!
//! Visible characters from the clipboard are kept. This encoder does not
//! insert WORD JOINER (U+2060) or other hidden prefixes, and does not strip
//! user-visible text. The only mutation is CRLF/LF → CR for the PTY, plus
//! neutralizing an embedded CSI 201~ so a paste cannot close the bracket.

use anyhow::{bail, Context, Result};
use std::time::Duration;

use crate::ai::PassthroughDecision;
use crate::ai::MULTI_STEP_STANDALONE;
use crate::shell_run::{
    decide_passthrough_enter_at_pty, pump_until, ShellPromptTracker, ShellRunState,
};
use crate::ssh_link::SshLink;
use crate::vt::VtTerminal;

pub const BRACKET_START: &str = "\u{1b}[200~";
pub const BRACKET_END: &str = "\u{1b}[201~";

/// Normalize line endings for PTY input: `\r\n` / `\n` → `\r`. Tabs and
/// Unicode (including CJK) are unchanged. Does not add a terminator.
pub fn normalize_pty_newlines(text: &str) -> String {
    text.replace("\r\n", "\r").replace('\n', "\r")
}

/// Clipboard text as it should appear in the 直通 input buffer / current line.
/// Line endings become `\n` (one logical break). No CSI wrappers.
pub fn visible_paste_text(text: &str) -> String {
    text.replace("\r\n", "\n").replace('\r', "\n")
}

fn neutralize_bracket_end(text: &str) -> String {
    // `\x1b[201~` inside the payload would end the bracket early. Change the
    // final `~` of that exact sequence only, so it is no longer the closer.
    text.replace(BRACKET_END, "\u{1b}[201^")
}

pub fn encode_pty_paste(text: &str, bracketed: bool) -> Vec<u8> {
    let normalized = normalize_pty_newlines(text);
    if !bracketed {
        return normalized.into_bytes();
    }
    let safe = neutralize_bracket_end(&normalized);
    let mut out = BRACKET_START.as_bytes().to_vec();
    out.extend_from_slice(safe.as_bytes());
    out.extend_from_slice(BRACKET_END.as_bytes());
    out
}

pub fn apply_paste_to_line(existing_line: &str, clipboard: &str) -> String {
    format!("{}{}", existing_line, visible_paste_text(clipboard))
}

/// Live fixture: paste must show on the prompt line, must not run a command
/// (or route AI) until a later standalone Enter, and must preserve CJK.
pub async fn exercise_terminal_paste(link: &SshLink) -> Result<()> {
    let mut vt = VtTerminal::new(80, 24);
    let mut tracker = ShellPromptTracker::new();
    pump_until(
        link,
        &mut vt,
        &mut tracker,
        Duration::from_secs(8),
        |vt, t| t.is_bare_prompt(&vt.snapshot().plain_text()),
    )
    .await
    .context("wait for fixture prompt before paste")?;

    // bash --rcfile interactive almost always enables DEC 2004 at the prompt.
    // If this image did not, still paste, but require the no-auto-exec check
    // only when the mode is on (otherwise a lone CR would run the command).
    let bracketed = vt.bracketed_paste();
    anyhow::ensure!(
        bracketed,
        "fixture bash should enable DEC 2004 at the prompt; bracketed paste was off"
    );
    let payload = "echo 请连续执行两条夹具命令";
    let bytes = encode_pty_paste(payload, bracketed);
    if bracketed {
        anyhow::ensure!(
            bytes.starts_with(BRACKET_START.as_bytes()) && bytes.ends_with(BRACKET_END.as_bytes()),
            "bracketed paste must wrap CSI 200~/201~"
        );
    }
    anyhow::ensure!(
        !bytes.windows(3).any(|w| w == [0xe2, 0x81, 0xa0]),
        "encoder must not insert U+2060 WORD JOINER"
    );
    link.write(&bytes).context("write encoded paste")?;

    pump_until(
        link,
        &mut vt,
        &mut tracker,
        Duration::from_secs(8),
        |vt, t| {
            let plain = vt.snapshot().plain_text();
            t.state == ShellRunState::Idle && plain.contains(payload)
        },
    )
    .await
    .context("pasted CJK should appear on screen")?;

    let after_paste = vt.snapshot().plain_text();
    let payload_runs = after_paste.matches(payload).count();
    anyhow::ensure!(
        payload_runs == 1,
        "paste must not auto-execute a command that would reprint the text, got {payload_runs} in {after_paste:?}"
    );
    anyhow::ensure!(
        tracker.state == ShellRunState::Idle,
        "paste must not start a command (state={:?})",
        tracker.state
    );
    anyhow::ensure!(
        apply_paste_to_line("", payload) == payload,
        "typed-line buffer must match the pasted visible text"
    );

    // This function is *not* the 直通 AI Enter test. It pastes a shell
    // command (`echo …`) and then itself writes CR so bash runs it. That
    // is why Round 10 auto-tests stayed green while the GUI, after pasting
    // the NL prompt 请连续执行两条夹具命令 and pressing Enter, gave
    // `command not found` instead of RouteAi. See
    // `exercise_paste_enter_routes_ai`.
    link.write(b"\r").context("submit after paste")?;
    pump_until(
        link,
        &mut vt,
        &mut tracker,
        Duration::from_secs(8),
        |vt, t| {
            let plain = vt.snapshot().plain_text();
            t.state == ShellRunState::Idle
                && plain.matches("请连续执行两条夹具命令").count() >= 2
                && t.is_bare_prompt(&plain)
        },
    )
    .await
    .context("after Enter, echo output should appear and prompt return")?;

    let final_text = vt.snapshot().plain_text();
    anyhow::ensure!(
        !final_text.contains('\u{2060}'),
        "U+2060 must not appear after paste+enter: {final_text:?}"
    );
    anyhow::ensure!(
        !final_text.contains("command not found"),
        "pasted echo must run as itself, not a broken token: {final_text:?}"
    );
    Ok(())
}

/// Live fixture: paste the documented NL prompt at a trusted idle prompt,
/// then take the *same* Enter decision the GUI `handle_terminal_input`
/// takes, against the live VT snapshot. Enter must RouteAi (not send CR
/// to bash). Ctrl+U must clear the shell line so bash does not execute
/// the pasted text. A trailing clipboard newline must not change that.
/// Busy / alt-screen still fail closed. A multi-line paste must not
/// auto-execute.
pub async fn exercise_paste_enter_routes_ai(link: &SshLink) -> Result<()> {
    async fn wait_idle_prompt(
        link: &SshLink,
        vt: &mut VtTerminal,
        tracker: &mut ShellPromptTracker,
    ) -> Result<()> {
        pump_until(link, vt, tracker, Duration::from_secs(8), |vt, t| {
            t.is_bare_prompt(&vt.snapshot().plain_text())
        })
        .await
        .context("wait for fixture prompt")
    }

    let mut vt = VtTerminal::new(80, 24);
    let mut tracker = ShellPromptTracker::new();
    wait_idle_prompt(link, &mut vt, &mut tracker).await?;
    anyhow::ensure!(
        vt.bracketed_paste(),
        "fixture bash should enable DEC 2004 at the prompt"
    );

    // Two clipboards: exact 11-char prompt, and the same line copied from a
    // text file (trailing newline). Both must route, neither may auto-exec.
    for (label, clipboard) in [
        ("plain", MULTI_STEP_STANDALONE.to_string()),
        ("trailing-newline", format!("{MULTI_STEP_STANDALONE}\n")),
    ] {
        let typed = apply_paste_to_line("", &clipboard);
        let bytes = encode_pty_paste(&clipboard, true);
        link.write(&bytes)
            .with_context(|| format!("write bracketed paste ({label})"))?;
        pump_until(
            link,
            &mut vt,
            &mut tracker,
            Duration::from_secs(8),
            |vt, t| {
                let plain = vt.snapshot().plain_text();
                t.state == ShellRunState::Idle && plain.contains(MULTI_STEP_STANDALONE)
            },
        )
        .await
        .with_context(|| format!("pasted NL prompt should appear ({label})"))?;

        let styled = vt.snapshot();
        let inverse_cells = styled
            .cells
            .iter()
            .flatten()
            .filter(|c| c.bg.to_u32() == crate::vt::DEFAULT_FG.to_u32())
            .count();
        eprintln!("[fixture-paste-style] case={label} inverse_cells={inverse_cells}");
        let plain = vt.snapshot().plain_text();
        anyhow::ensure!(
            !plain.contains("command not found"),
            "paste must not auto-exec ({label}): {plain:?}"
        );
        anyhow::ensure!(
            tracker.state == ShellRunState::Idle,
            "paste must leave the prompt Idle ({label}, state={:?})",
            tracker.state
        );
        anyhow::ensure!(
            plain.matches(MULTI_STEP_STANDALONE).count() == 1,
            "paste must appear once and not run ({label}): {plain:?}"
        );

        // Decision must work with the real VT snapshot, including the
        // GUI-red case where typed_line was empty after a successful paste.
        for (typed_case, line) in [("buffer", typed.as_str()), ("empty-buffer", "")] {
            let decision = decide_passthrough_enter_at_pty(
                &tracker,
                vt.snapshot().alt_screen,
                &plain,
                line,
                true,
                false,
                false,
            );
            match decision {
                PassthroughDecision::RouteAi { query } => {
                    anyhow::ensure!(
                        query == MULTI_STEP_STANDALONE,
                        "{label}/{typed_case}: expected RouteAi query {MULTI_STEP_STANDALONE:?}, got {query:?}; typed={line:?}; plain={plain:?}"
                    );
                }
                other => {
                    bail!(
                        "{label}/{typed_case}: expected RouteAi, got {other:?}; typed={line:?}; plain={plain:?}; state={:?}",
                        tracker.state
                    );
                }
            }
        }

        // Ctrl+U (0x15) must clear the line; bash must not run it.
        link.write(&[0x15])
            .context("write Ctrl+U to clear the pasted line")?;
        pump_until(
            link,
            &mut vt,
            &mut tracker,
            Duration::from_secs(8),
            |vt, t| {
                let last = vt
                    .snapshot()
                    .plain_text()
                    .lines()
                    .rev()
                    .find(|l| !l.trim().is_empty())
                    .unwrap_or("")
                    .trim()
                    .to_string();
                t.is_bare_prompt(&vt.snapshot().plain_text())
            },
        )
        .await
        .with_context(|| format!("Ctrl+U should restore a bare prompt ({label})"))?;
        let cleared = vt.snapshot();
        let inverse_cells = cleared
            .cells
            .iter()
            .flatten()
            .filter(|c| c.bg.to_u32() == crate::vt::DEFAULT_FG.to_u32())
            .count();
        eprintln!("[fixture-cleared-style] case={label} inverse_cells={inverse_cells}");
        let after_clear = vt.snapshot().plain_text();
        anyhow::ensure!(
            !after_clear.contains("command not found"),
            "Ctrl+U must not submit the line ({label}): {after_clear:?}"
        );
    }

    // Multi-line paste must not auto-execute the second line.
    let multiline = format!("{MULTI_STEP_STANDALONE}\necho PASTE_MUST_NOT_AUTO_EXEC\n");
    link.write(&encode_pty_paste(&multiline, true))
        .context("write multi-line paste")?;
    pump_until(
        link,
        &mut vt,
        &mut tracker,
        Duration::from_secs(8),
        |vt, t| {
            let plain = vt.snapshot().plain_text();
            t.state == ShellRunState::Idle && plain.contains(MULTI_STEP_STANDALONE)
        },
    )
    .await
    .context("multi-line paste should appear")?;
    let multi_plain = vt.snapshot().plain_text();
    anyhow::ensure!(
        !multi_plain.contains("PASTE_MUST_NOT_AUTO_EXEC")
            || multi_plain.matches("PASTE_MUST_NOT_AUTO_EXEC").count() == 1
                && !multi_plain.contains("command not found"),
        "multi-line paste must not auto-run: {multi_plain:?}"
    );
    anyhow::ensure!(
        !multi_plain
            .lines()
            .any(|l| l.trim() == "PASTE_MUST_NOT_AUTO_EXEC"),
        "echo output from a multi-line paste must not appear: {multi_plain:?}"
    );
    anyhow::ensure!(
        tracker.state == ShellRunState::Idle,
        "multi-line paste must not start a command, state={:?}",
        tracker.state
    );
    link.write(&[0x15]).context("clear multi-line paste")?;
    pump_until(
        link,
        &mut vt,
        &mut tracker,
        Duration::from_secs(8),
        |vt, t| {
            let last = vt
                .snapshot()
                .plain_text()
                .lines()
                .rev()
                .find(|l| !l.trim().is_empty())
                .unwrap_or("")
                .trim()
                .to_string();
            t.is_bare_prompt(&vt.snapshot().plain_text())
        },
    )
    .await
    .ok();

    // Busy: a running command must still never RouteAi, even if the
    // classifier is shown the NL prompt as typed_line.
    link.write(b"sleep 3\r")
        .context("start sleep to enter Busy")?;
    pump_until(
        link,
        &mut vt,
        &mut tracker,
        Duration::from_secs(8),
        |_vt, t| t.state == ShellRunState::Busy,
    )
    .await
    .context("sleep should mark the prompt Busy")?;
    let busy_plain = vt.snapshot().plain_text();
    let busy_decision = decide_passthrough_enter_at_pty(
        &tracker,
        false,
        &busy_plain,
        MULTI_STEP_STANDALONE,
        true,
        false,
        false,
    );
    anyhow::ensure!(
        matches!(busy_decision, PassthroughDecision::Passthrough),
        "Busy must not RouteAi, got {busy_decision:?}; plain={busy_plain:?}"
    );
    pump_until(
        link,
        &mut vt,
        &mut tracker,
        Duration::from_secs(8),
        |vt, t| t.is_bare_prompt(&vt.snapshot().plain_text()),
    )
    .await
    .context("sleep should end and restore the prompt")?;

    Ok(())
}

/// Live fixture: start this host's procps `top` (primary buffer, no 1049),
/// paste the Chinese NL prompt the same way the GUI does, then send the
/// same bytes a focused 直通 terminal would send for `q` and Ctrl+C.
///
/// Round 11 GUI: paste reached top (`Unknown command - try 'h' for help`)
/// and the same PID stayed running; later `q` / Ctrl+C in the window did
/// not exit. This test writes those bytes directly to the fixture PTY so
/// we can tell delivery-to-process apart from GUI focus/key swallowing.
pub async fn exercise_top_paste_control_keys(link: &SshLink) -> Result<()> {
    let mut vt = VtTerminal::new(80, 24);
    let mut tracker = ShellPromptTracker::new();
    pump_until(
        link,
        &mut vt,
        &mut tracker,
        Duration::from_secs(8),
        |vt, t| t.is_bare_prompt(&vt.snapshot().plain_text()),
    )
    .await
    .context("wait for fixture prompt before top")?;

    tracker.on_user_submit("top");
    link.write(b"top\r").context("start top")?;
    pump_until(
        link,
        &mut vt,
        &mut tracker,
        Duration::from_secs(8),
        |vt, t| {
            let text = vt.snapshot().plain_text();
            t.state == ShellRunState::Busy
                && (text.contains("PID") || text.contains("Tasks") || text.contains("load average"))
        },
    )
    .await
    .context("top should start on the fixture PTY")?;
    anyhow::ensure!(
        !vt.snapshot().alt_screen,
        "this host's top must not be assumed to use 1049"
    );

    // Control: a bare q in a fresh top must exit independently of paste.
    link.write(b"q").context("clean top bare q")?;
    let clean_q = pump_until(
        link,
        &mut vt,
        &mut tracker,
        Duration::from_secs(3),
        |_, t| t.state == ShellRunState::Idle,
    )
    .await
    .is_ok();
    eprintln!(
        "[top-key-path] clean_top_bare_q_idle={clean_q} state={:?}",
        tracker.state
    );
    if !clean_q {
        link.write(b"\x03").context("recover clean top")?;
        pump_until(
            link,
            &mut vt,
            &mut tracker,
            Duration::from_secs(4),
            |_, t| t.state == ShellRunState::Idle,
        )
        .await?;
    }
    vt = VtTerminal::new(80, 24);
    tracker.on_user_submit("top");
    link.write(b"top\r")
        .context("restart top paste diagnostic")?;
    pump_until(
        link,
        &mut vt,
        &mut tracker,
        Duration::from_secs(4),
        |vt, t| t.state == ShellRunState::Busy && vt.snapshot().plain_text().contains("PID"),
    )
    .await?;
    let bracketed = vt.bracketed_paste();
    let clipboard = MULTI_STEP_STANDALONE;
    let bytes = encode_pty_paste(clipboard, bracketed);
    link.write(&bytes)
        .context("write GUI-shaped paste into top")?;
    pump_until(
        link,
        &mut vt,
        &mut tracker,
        Duration::from_secs(4),
        |vt, _t| vt.snapshot().plain_text().contains("Unknown command"),
    )
    .await
    .context("paste must be delivered to top (Unknown command), as in Round 11 shot 05a")?;
    anyhow::ensure!(
        tracker.state == ShellRunState::Busy,
        "top must stay Busy after paste, state={:?}",
        tracker.state
    );
    anyhow::ensure!(
        !tracker.is_bare_prompt(&vt.snapshot().plain_text()),
        "paste must not have exited top by itself: {}",
        vt.snapshot().plain_text()
    );

    // A subsequent Enter during top must stay Passthrough (already proven in
    // GUI). Then the control keys the user typed must actually exit.
    let decision = decide_passthrough_enter_at_pty(
        &tracker,
        vt.snapshot().alt_screen,
        &vt.snapshot().plain_text(),
        clipboard,
        true,
        false,
        false,
    );
    anyhow::ensure!(
        matches!(decision, PassthroughDecision::Passthrough),
        "Enter during top must not RouteAi, got {decision:?}"
    );

    // Match the GUI exactly: it really forwards Enter while top owns the
    // primary grid. Merely asserting the classifier without writing CR left
    // the previous test blind to top's command-line editor state.
    link.write(b"\r").context("GUI Enter after top paste")?;
    tokio::time::sleep(Duration::from_millis(200)).await;
    // `q` first — the documented interactive quit. This is what the GUI
    // should have written when the user pressed q.
    tokio::time::sleep(Duration::from_millis(200)).await;
    link.write(b"q").context("write q to PTY")?;
    let q_started = std::time::Instant::now();
    let q_ok = pump_until(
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
    eprintln!(
        "[top-key-path] paste_enter_then_q_gate_ready={q_ok} elapsed_ms={} osc_state={:?} cursor_row={} cursor_line_is_prompt={} last_nonempty_is_prompt={} kill_prompt={} unknown_notice={}",
        q_started.elapsed().as_millis(),
        tracker.state,
        vt.snapshot().cursor_row,
        vt.snapshot()
            .lines
            .get(vt.snapshot().cursor_row)
            .is_some_and(|s| tracker.is_bare_prompt(s)),
        vt.snapshot()
            .lines
            .iter()
            .rfind(|s| !s.trim().is_empty())
            .is_some_and(|s| tracker.is_bare_prompt(s)),
        vt.snapshot().plain_text().contains("Kill"),
        vt.snapshot().plain_text().contains("Unknown command")
    );
    if !q_ok {
        // Diagnostic only: q+Enter must not be conflated with a bare q pass.
        link.write(b"\r").context("diagnose q with Enter")?;
        let q_enter_ok = pump_until(
            link,
            &mut vt,
            &mut tracker,
            Duration::from_secs(2),
            |_, t| t.state == ShellRunState::Idle,
        )
        .await
        .is_ok();
        eprintln!(
            "[top-key-path] q_then_extra_enter_idle={q_enter_ok} state={:?}",
            tracker.state
        );
    }
    if !q_ok {
        // Ctrl+C (0x03) — SIGINT to the foreground process group, same byte
        // handle_terminal_input writes. Retry once like a user mashing Ctrl+C.
        link.write(&[0x03]).context("write Ctrl+C")?;
        let int_ok = pump_until(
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
        if !int_ok {
            link.write(&[0x03]).context("write second Ctrl+C")?;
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
            .with_context(|| {
                format!(
                    "prompt did not return after paste + q + two Ctrl+C; state={:?} text={:?}",
                    tracker.state,
                    vt.snapshot().plain_text()
                )
            })?;
        }
    }

    // Multi-line clipboard while top is running must not execute after quit.
    tracker.on_user_submit("top");
    link.write(b"top\r")
        .context("restart top for multi-line paste")?;
    pump_until(
        link,
        &mut vt,
        &mut tracker,
        Duration::from_secs(8),
        |vt, t| {
            let text = vt.snapshot().plain_text();
            t.state == ShellRunState::Busy
                && (text.contains("PID") || text.contains("Tasks") || text.contains("load average"))
        },
    )
    .await
    .context("top should start again for multi-line paste")?;
    let multi = "echo TUI_PASTE_MUST_NOT_RUN\nsecond line\n";
    link.write(&encode_pty_paste(multi, vt.bracketed_paste()))
        .context("write multi-line paste into top")?;
    tokio::time::sleep(Duration::from_millis(400)).await;
    pump_until(
        link,
        &mut vt,
        &mut tracker,
        Duration::from_secs(2),
        |_vt, _t| true,
    )
    .await
    .ok();
    anyhow::ensure!(
        tracker.state == ShellRunState::Busy,
        "multi-line paste must not exit top, state={:?}",
        tracker.state
    );
    link.write(b"q")
        .context("quit top after multi-line paste")?;
    pump_until(
        link,
        &mut vt,
        &mut tracker,
        Duration::from_secs(5),
        |vt, t| {
            t.state == ShellRunState::Idle
                && t.may_route_nl(false, &vt.snapshot().plain_text(), "帮我列出文件")
        },
    )
    .await
    .context("q must restore the prompt after a TUI multi-line paste")?;
    let after = vt.snapshot().plain_text();
    anyhow::ensure!(
        !after.lines().any(|l| l.trim() == "TUI_PASTE_MUST_NOT_RUN"),
        "multi-line paste must not run as a shell command after top exits: {after:?}"
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bracketed_wraps_and_keeps_cjk() {
        let text = "请连续执行两条夹具命令";
        let out = encode_pty_paste(text, true);
        let s = String::from_utf8(out).unwrap();
        assert!(s.starts_with(BRACKET_START) && s.ends_with(BRACKET_END));
        assert!(s.contains(text));
        assert!(!s.contains('\u{2060}'));
        assert_eq!(visible_paste_text(text), text);
    }

    #[test]
    fn unbracketed_has_no_wrappers() {
        let out = encode_pty_paste("echo ok", false);
        assert_eq!(out, b"echo ok");
    }

    #[test]
    fn newlines_become_cr_and_stay_inside_brackets() {
        let out = encode_pty_paste("echo A\necho B\r\necho C", true);
        let s = String::from_utf8(out).unwrap();
        assert!(s.starts_with(BRACKET_START) && s.ends_with(BRACKET_END));
        let inner = &s[BRACKET_START.len()..s.len() - BRACKET_END.len()];
        assert_eq!(inner, "echo A\recho B\recho C");
        assert_eq!(
            visible_paste_text("echo A\necho B\r\necho C"),
            "echo A\necho B\necho C"
        );
    }

    #[test]
    fn does_not_strip_user_invisible_if_already_in_clipboard() {
        // Encoder must not add a prefix; if the user clipboard already has
        // U+2060 we keep it (source text), we just never insert our own.
        let text = "\u{2060}sleep 60";
        let s = String::from_utf8(encode_pty_paste(text, false)).unwrap();
        assert_eq!(s, text);
    }

    #[test]
    fn embedded_bracket_end_is_neutralized() {
        let text = format!("evil{}rm", BRACKET_END);
        let s = String::from_utf8(encode_pty_paste(&text, true)).unwrap();
        let inner = &s[BRACKET_START.len()..s.len() - BRACKET_END.len()];
        assert!(
            !inner.contains(BRACKET_END),
            "payload must not contain a closer: {inner:?}"
        );
        assert!(inner.contains("evil") && inner.contains("rm"));
    }

    #[test]
    fn appends_to_existing_typed_line() {
        assert_eq!(
            apply_paste_to_line("echo ", "MOCK-ROUND8-FIRST"),
            "echo MOCK-ROUND8-FIRST"
        );
    }

    #[test]
    fn vt_tracks_bracketed_paste_mode() {
        let mut vt = VtTerminal::new(40, 10);
        assert!(!vt.bracketed_paste());
        vt.advance(b"\x1b[?2004h");
        assert!(vt.bracketed_paste());
        vt.advance(b"\x1b[?2004l");
        assert!(!vt.bracketed_paste());
    }

    #[cfg(unix)]
    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn live_fixture_paste_nl_prompt_enter_routes_ai() {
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
        exercise_paste_enter_routes_ai(&link)
            .await
            .expect("paste + Enter at a trusted prompt must RouteAi and Ctrl+U must not exec");
        link.disconnect().await;
    }

    fn host_top_procs() -> String {
        std::process::Command::new("ps")
            .args(["-eo", "pid,pgid,tpgid,stat,cmd"])
            .output()
            .ok()
            .map(|o| {
                String::from_utf8_lossy(&o.stdout)
                    .lines()
                    .filter(|l| {
                        let t = l.trim();
                        t.contains(" top") || t.ends_with(" top") || t.contains(" /usr/bin/top")
                    })
                    .collect::<Vec<_>>()
                    .join("\n")
            })
            .unwrap_or_default()
    }

    /// Real fixture `top` (procps-ng, primary buffer) + clipboard paste +
    /// control keys. This is the Round 11 GUI failure path, not an encoder
    /// unit test. Records whether paste reached top, whether the process
    /// stayed alive, and which write (`q` / 0x03) actually restored the
    /// prompt.
    #[cfg(unix)]
    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn live_fixture_top_paste_then_q_and_ctrl_c() {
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
        exercise_top_paste_control_keys(&link)
            .await
            .expect("top + paste + q/Ctrl+C must restore the prompt");
        link.disconnect().await;
    }
}
