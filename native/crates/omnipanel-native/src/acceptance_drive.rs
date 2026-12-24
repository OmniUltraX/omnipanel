//! Isolated-acceptance-only driver.
//!
//! Armed only when both `OMNIPANEL_NATIVE_ACCEPTANCE_SCRIPT` and
//! `OMNIPANEL_NATIVE_HOME` are set, and the script path canonicalizes inside
//! that HOME. Normal manual UI is unchanged when the env vars are absent.
//! Stamp files are written under `$OMNIPANEL_NATIVE_HOME/acceptance/`.

use omnipanel_app_core::serde_json;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use gpui_kit::{AppContext, Context, Window};
use omnipanel_app_core::terminal_settings::CursorStyle;

use super::NativeApp;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Step {
    WaitMs(u64),
    WaitConnected(u64),
    PtyWriteLine(String),
    TerminalType(String),
    TerminalKey(String),
    PublicProtocol(String, String),
    WaitAi(String),
    StampAi(String),
    OpenSettings,
    DraftCursorStyle(CursorStyle),
    DraftCursorBlink(bool),
    DraftScrollback(u32),
    DraftCopyOnSelect(bool),
    DraftHistoryPersist(bool),
    CancelSettings,
    SaveSettings,
    StampCursor(String),
    SeedClipboard(String),
    StampClipboard(String),
    SelectTextAndRelease(String),
    CommandBarSubmit(String),
    StampHistoryCount(String),
    Stamp(String),
    Done,
}

pub fn script_path() -> Result<Option<PathBuf>, String> {
    let script = match std::env::var_os("OMNIPANEL_NATIVE_ACCEPTANCE_SCRIPT") {
        Some(v) if !v.is_empty() => PathBuf::from(v),
        _ => return Ok(None),
    };
    let home = match std::env::var_os("OMNIPANEL_NATIVE_HOME") {
        Some(v) if !v.is_empty() => PathBuf::from(v),
        _ => {
            return Err(
                "OMNIPANEL_NATIVE_ACCEPTANCE_SCRIPT set without OMNIPANEL_NATIVE_HOME".into(),
            );
        }
    };
    if !home.is_absolute() || !script.is_absolute() {
        return Err("acceptance HOME and script must be absolute paths".into());
    }
    if !home.exists() {
        return Err("OMNIPANEL_NATIVE_HOME does not exist".into());
    }
    if !script.exists() {
        return Err(format!("acceptance script missing: {}", script.display()));
    }
    let home = home
        .canonicalize()
        .map_err(|e| format!("HOME canonicalize: {e}"))?;
    let script = script
        .canonicalize()
        .map_err(|e| format!("script canonicalize: {e}"))?;
    if !script.starts_with(&home) {
        return Err("acceptance script must live under OMNIPANEL_NATIVE_HOME".into());
    }
    Ok(Some(script))
}

pub fn load_script(path: &Path) -> Result<Vec<Step>, String> {
    let text = std::fs::read_to_string(path).map_err(|e| format!("read script: {e}"))?;
    parse_script(&text)
}

pub fn parse_script(text: &str) -> Result<Vec<Step>, String> {
    let mut steps = Vec::new();
    for (i, raw) in text.lines().enumerate() {
        let line = raw.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let (cmd, rest) = match line.split_once(char::is_whitespace) {
            Some((c, r)) => (c, r.trim()),
            None => (line, ""),
        };
        let step = match cmd {
            "wait_ms" => Step::WaitMs(parse_u64(rest, i)?),
            "wait_connected" => Step::WaitConnected(parse_u64(rest, i)?),
            "terminal_type" => {
                if rest.is_empty() || rest.len()>4096 || rest.chars().any(char::is_control) { return Err("terminal_type requires a bounded single line".into()); }
                Step::TerminalType(rest.into())
            }
            "terminal_key" if matches!(rest,"enter"|"ctrl-c") => Step::TerminalKey(rest.into()),
            "wait_ai" if matches!(rest,"prompt"|"done"|"pending-first"|"pending-second"|"no-pending") => Step::WaitAi(rest.into()),
            "public_protocol" => {
                let (endpoint,model)=rest.split_once(' ').ok_or("public_protocol needs endpoint model")?;
                validate_public_protocol(endpoint,model)?;
                Step::PublicProtocol(endpoint.into(),model.into())
            }
            "stamp_ai" => Step::StampAi(parse_stamp_name(rest,i)?),
            "pty_write_line" => Step::PtyWriteLine(rest.to_string()),
            "open_settings" => require_empty(cmd, rest, i).map(|_| Step::OpenSettings)?,
            "draft_cursor_style" => Step::DraftCursorStyle(parse_cursor_style(rest, i)?),
            "draft_cursor_blink" => Step::DraftCursorBlink(parse_bool(rest, i)?),
            "draft_scrollback" => Step::DraftScrollback(parse_u32(rest, i)?),
            "draft_copy_on_select" => Step::DraftCopyOnSelect(parse_bool(rest, i)?),
            "draft_history_persist" => Step::DraftHistoryPersist(parse_bool(rest, i)?),
            "cancel_settings" => require_empty(cmd, rest, i).map(|_| Step::CancelSettings)?,
            "save_settings" => require_empty(cmd, rest, i).map(|_| Step::SaveSettings)?,
            "stamp_cursor" => Step::StampCursor(parse_stamp_name(rest, i)?),
            "seed_clipboard" => Step::SeedClipboard(rest.to_string()),
            "stamp_clipboard" => Step::StampClipboard(parse_stamp_name(rest, i)?),
            "select_text_and_release" => {
                if rest.is_empty() {
                    return Err(format!("line {}: select_text_and_release needs text", i + 1));
                }
                Step::SelectTextAndRelease(rest.to_string())
            }
            "commandbar_submit" => {
                if rest.is_empty() {
                    return Err(format!("line {}: commandbar_submit needs a command", i + 1));
                }
                Step::CommandBarSubmit(rest.to_string())
            }
            "stamp_history_count" => Step::StampHistoryCount(parse_stamp_name(rest, i)?),
            "stamp" => Step::Stamp(parse_stamp_name(rest, i)?),
            "done" => require_empty(cmd, rest, i).map(|_| Step::Done)?,
            other => return Err(format!("line {}: unknown op {other}", i + 1)),
        };
        steps.push(step);
    }
    if steps.is_empty() {
        return Err("acceptance script has no steps".into());
    }
    Ok(steps)
}

fn validate_public_protocol(endpoint:&str, model:&str)->Result<(),String>{
    let port=endpoint.strip_prefix("http://127.0.0.1:").and_then(|v|v.strip_suffix("/v1")).and_then(|v|v.parse::<u16>().ok());
    if !port.is_some_and(|p|p>=1024) || !matches!(model,"public-text"|"public-tools"|"public-tools-powershell") {return Err("only public synthetic loopback endpoint and model allowed".into());}Ok(())
}

fn parse_u64(rest: &str, i: usize) -> Result<u64, String> {
    rest.parse::<u64>()
        .map_err(|_| format!("line {}: expected integer, got {rest:?}", i + 1))
}

fn parse_u32(rest: &str, i: usize) -> Result<u32, String> {
    rest.parse::<u32>()
        .map_err(|_| format!("line {}: expected integer, got {rest:?}", i + 1))
}

fn parse_bool(rest: &str, i: usize) -> Result<bool, String> {
    match rest {
        "on" | "true" | "1" => Ok(true),
        "off" | "false" | "0" => Ok(false),
        _ => Err(format!("line {}: expected on/off, got {rest:?}", i + 1)),
    }
}

fn parse_cursor_style(rest: &str, i: usize) -> Result<CursorStyle, String> {
    match rest {
        "bar" => Ok(CursorStyle::Bar),
        "block" => Ok(CursorStyle::Block),
        "underline" => Ok(CursorStyle::Underline),
        _ => Err(format!(
            "line {}: expected bar/block/underline, got {rest:?}",
            i + 1
        )),
    }
}

fn parse_stamp_name(rest: &str, i: usize) -> Result<String, String> {
    if rest.is_empty()
        || !rest
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
    {
        return Err(format!(
            "line {}: stamp name must be ascii alphanumeric/_/-",
            i + 1
        ));
    }
    Ok(rest.to_string())
}

fn require_empty(cmd: &str, rest: &str, i: usize) -> Result<(), String> {
    if rest.is_empty() {
        Ok(())
    } else {
        Err(format!("line {}: {cmd} takes no argument", i + 1))
    }
}

fn acceptance_dir() -> Option<PathBuf> {
    let home = std::env::var_os("OMNIPANEL_NATIVE_HOME")?;
    if home.is_empty() {
        return None;
    }
    Some(PathBuf::from(home).join("acceptance"))
}

impl NativeApp {
    pub(super) fn start_acceptance_drive(&mut self, _window: &mut Window, cx: &mut Context<Self>) {
        let script = match script_path() {
            Ok(None) => return,
            Ok(Some(path)) => path,
            Err(e) => {
                eprintln!("[acceptance-drive] disarmed: {e}");
                write_status_file("error", &e);
                return;
            }
        };
        let steps = match load_script(&script) {
            Ok(steps) => steps,
            Err(e) => {
                eprintln!("[acceptance-drive] {e}");
                write_status_file("error", &e);
                return;
            }
        };
        eprintln!(
            "[acceptance-drive] armed steps={} script={}",
            steps.len(),
            script.display()
        );
        write_status_file("running", "armed");
        let window_handle = _window.window_handle();
        cx.spawn(async move |this, cx| {
            for step in steps {
                match step {
                    Step::TerminalType(text) => {
                        let _=this.update_in(cx,|a,w,cx|a.restore_terminal_key_focus(w,cx));
                        for ch in text.chars() {
                            let k=gpui_kit::Keystroke{modifiers:Default::default(),key:if ch==' ' {"space".into()}else{ch.to_string()},key_char:Some(ch.to_string())};
                            let _=cx.update_window(window_handle,|_,w,cx|{w.dispatch_event(gpui_kit::PlatformInput::KeyDown(gpui_kit::KeyDownEvent{keystroke:k.clone(),is_held:false,prefer_character_input:false}),cx);});
                            let _=cx.update_window(window_handle,|_,w,cx|{w.dispatch_event(gpui_kit::PlatformInput::KeyUp(gpui_kit::KeyUpEvent{keystroke:k}),cx);});
                            cx.background_executor().timer(Duration::from_millis(8)).await;
                        }
                    }
                    Step::TerminalKey(key) => {
                        let _=this.update_in(cx,|a,w,cx|a.restore_terminal_key_focus(w,cx));
                        let k=gpui_kit::Keystroke::parse(if key=="enter" {"enter"}else{"ctrl-c"}).unwrap();
                        let _=cx.update_window(window_handle,|_,w,cx|{w.dispatch_event(gpui_kit::PlatformInput::KeyDown(gpui_kit::KeyDownEvent{keystroke:k.clone(),is_held:false,prefer_character_input:false}),cx);});
                        let _=cx.update_window(window_handle,|_,w,cx|{w.dispatch_event(gpui_kit::PlatformInput::KeyUp(gpui_kit::KeyUpEvent{keystroke:k}),cx);});
                    }
                    Step::WaitAi(state) => {
                        let start=Instant::now();
                        loop {
                            let ok=this.update(cx,|a,_|a.term().is_some_and(|s|match state.as_str(){
                                "prompt" => s.prompt.is_bare_prompt(&s.vt.snapshot().plain_text()) && s.prompt.cwd.is_some(),
                                "done" => s.work_status==omnipanel_app_core::ai::WorkStatus::Done,
                                "pending-first"=>s.pending.as_ref().is_some_and(|p|p.command.contains("FIRST")),
                                "pending-second"=>s.pending.as_ref().is_some_and(|p|p.command.contains("SECOND")),
                                "no-pending"=>s.pending.is_none(),_=>false,
                            })).unwrap_or(false);
                            if ok {break;}
                            if start.elapsed()>Duration::from_secs(35) {let _=this.update(cx,|a,_|{a.stamp_ai("timeout");a.write_acceptance_status("error",&format!("wait_ai {state} timeout"));});return;}
                            cx.background_executor().timer(Duration::from_millis(50)).await;
                        }
                    }
                    Step::WaitMs(ms) => {
                        cx.background_executor()
                            .timer(Duration::from_millis(ms))
                            .await;
                    }
                    Step::WaitConnected(ms) => {
                        let start = Instant::now();
                        loop {
                            let ok = this
                                .update(cx, |this, _cx| this.term().is_some_and(|s| s.connected()))
                                .unwrap_or(false);
                            if ok {
                                break;
                            }
                            if start.elapsed().as_millis() as u64 >= ms {
                                let _ = this.update(cx, |this, _| {
                                    this.write_acceptance_status("error", "wait_connected timeout");
                                });
                                return;
                            }
                            cx.background_executor()
                                .timer(Duration::from_millis(50))
                                .await;
                        }
                    }
                    other => {
                        let failed = this
                            .update_in(cx, |this, window, cx| this.run_acceptance_step(other, window, cx))
                            .unwrap_or(Some("acceptance update failed".into()));
                        if let Some(err) = failed {
                            let _ = this.update(cx, |this, _| {
                                this.write_acceptance_status("error", &err);
                            });
                            return;
                        }
                    }
                }
            }
        })
        .detach();
    }

    /// Returns `Some(error)` to abort the script.
    fn run_acceptance_step(
        &mut self,
        step: Step,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<String> {
        match step {
            Step::WaitMs(_) | Step::WaitConnected(_) | Step::TerminalType(_) | Step::TerminalKey(_) | Step::WaitAi(_) => None,
            Step::PublicProtocol(endpoint,model) => {
                if let Err(e)=validate_public_protocol(&endpoint,&model){return Some(e);}
                // ai_request retains the last generation after Done; it is not a busy flag.
                if self.term().is_some_and(|s|s.pending.is_some() || !matches!(s.work_status, omnipanel_app_core::ai::WorkStatus::Input | omnipanel_app_core::ai::WorkStatus::Done | omnipanel_app_core::ai::WorkStatus::Cancelled | omnipanel_app_core::ai::WorkStatus::Failed)){return Some("public_protocol: request still active".into());}
                let config=omnipanel_app_core::ai::configured::ProviderConfig{endpoint,model,timeout_seconds:10,..Default::default()};
                if let Err(e)=config.save(&self.data_root){return Some(e);}
                self.provider_settings.applied=config;
                self.provider_settings.credential=Some(omnipanel_app_core::ai::protocol_fixture::PUBLIC_TOKEN.into());
                cx.notify();None
            }
            Step::StampAi(name) => {self.stamp_ai(&name);self.write_acceptance_stamp(&format!("{name}-a11y"),window.debug_a11y_tree_json().as_deref().unwrap_or("inactive"));None},
            Step::PtyWriteLine(line) => {
                let mut bytes = line.into_bytes();
                bytes.push(b'\r');
                match self.term().and_then(|s| s.ssh.as_ref()) {
                    Some(link) => {
                        if let Err(err) = link.write(&bytes) {
                            return Some(format!("pty_write_line: {err}"));
                        }
                        None
                    }
                    None => Some("pty_write_line: no live PTY".into()),
                }
            }
            Step::OpenSettings => {
                self.open_terminal_settings(window, cx);
                None
            }
            Step::DraftCursorStyle(style) => {
                self.settings.cursor_style = style;
                self.settings.error = None;
                cx.notify();
                None
            }
            Step::DraftCursorBlink(value) => {
                self.settings.cursor_blink = value;
                self.settings.error = None;
                cx.notify();
                None
            }
            Step::DraftScrollback(n) => {
                self.settings.scrollback_lines = n;
                self.settings.error = None;
                cx.notify();
                None
            }
            Step::DraftCopyOnSelect(value) => {
                self.settings.copy_on_select = value;
                self.settings.error = None;
                cx.notify();
                None
            }
            Step::DraftHistoryPersist(value) => {
                self.settings.history_persist = value;
                self.settings.error = None;
                cx.notify();
                None
            }
            Step::StampCursor(name) => {
                cx.notify();
                let view = self.terminal.read(cx);
                let blink = view.cursor_blink;
                let body = if let Some(p) = view.last_cursor_paint.as_ref() {
                    format!(
                        "lit={}\nstyle={:?}\nx={}\ny={}\nblink={blink}\n",
                        p.lit, p.style, p.x, p.y
                    )
                } else {
                    format!("paint=none\nblink={blink}\n")
                };
                self.write_acceptance_stamp(&name, &body);
                None
            }
            Step::SeedClipboard(text) => {
                cx.write_to_clipboard(gpui_kit::ClipboardItem::new_string(text));
                None
            }
            Step::StampClipboard(name) => {
                let text = cx
                    .read_from_clipboard()
                    .and_then(|item| item.text())
                    .unwrap_or_default();
                self.write_acceptance_stamp(&name, &text);
                None
            }
            Step::SelectTextAndRelease(needle) => {
                let selected = self.term().is_some_and(|s| {
                    s.document.selection.borrow_mut().select_needle(&needle)
                });
                if !selected {
                    return Some(format!("select_text_and_release: {needle:?} not in live document"));
                }
                let extracted = self
                    .term()
                    .and_then(|s| s.document.selection.borrow().text())
                    .unwrap_or_default();
                let applied = self.settings.applied.copy_on_select;
                // Same order as pointer MouseUp: copy while the document
                // selection is intact, then notify for highlight. A typography
                // save clears geometry; a paint-on-notify must not wipe the
                // range before the clipboard write.
                let copied = self.maybe_copy_on_select(cx);
                if let Some(range) = self.term().and_then(|s| {
                    s.document
                        .selection
                        .borrow()
                        .range(crate::document_selection::LIVE_BLOCK)
                }) {
                    self.terminal.update(cx, |t, cx| {
                        t.set_document_range(Some(range));
                        cx.notify();
                    });
                }
                self.write_acceptance_stamp(
                    "select-last",
                    &format!(
                        "needle={needle}\napplied={applied}\nselected={selected}\ntext={extracted}\ncopied={copied}\n"
                    ),
                );
                None
            }
            Step::CommandBarSubmit(line) => {
                use omnipanel_app_core::ai::TerminalInputMode;
                if self.term().map(|s| s.input_mode) != Some(TerminalInputMode::External) {
                    self.toggle_input_mode(cx);
                }
                self.command_input.update(cx, |i, cx| {
                    i.set_value(line.clone(), window, cx);
                });
                self.submit_command_bar(window, cx);
                None
            }
            Step::StampHistoryCount(name) => {
                let count = match (self.term(), self.history.store.as_ref()) {
                    (Some(s), Some(store)) => store
                        .terminal_history_load_session(&s.history_session_id)
                        .map(|rows| rows.len())
                        .unwrap_or(0),
                    _ => 0,
                };
                let persist = self.settings.applied.history_persist;
                self.write_acceptance_stamp(
                    &name,
                    &format!("count={count}\npersist={persist}\n"),
                );
                None
            }
            Step::CancelSettings => {
                self.close_terminal_settings(window, cx);
                None
            }
            Step::SaveSettings => {
                self.save_terminal_settings(window, cx);
                if let Some(err) = self.settings.error.clone() {
                    Some(format!("save_settings: {err}"))
                } else if self.settings.open {
                    Some("save_settings: panel still open".into())
                } else {
                    None
                }
            }
            Step::Stamp(name) => {
                self.write_acceptance_stamp(&name, "ok");
                None
            }
            Step::Done => {
                self.write_acceptance_status("ok", "done");
                self.write_acceptance_stamp("done", "ok");
                None
            }
        }
    }

    fn stamp_ai(&self,name:&str) {
        if let Some(s)=self.term(){
            let selection=s.document.selection.borrow();let viewport=selection.viewport;
            let layouts=selection.rich.values().map(|l|{let b=l.bounds();let visible=viewport.is_some_and(|v|b.bottom()>v.top()&&b.top()<v.bottom()&&b.right()>v.left()&&b.left()<v.right());serde_json::json!({"text":l.text(),"bounds":format!("{b:?}"),"viewport_intersects":visible})}).collect::<Vec<_>>();
            let rows=self.history.store.as_ref().and_then(|store|store.terminal_history_load_session(&s.history_session_id).ok()).unwrap_or_default();
            let data=serde_json::json!({"input_method":"GPUI production PlatformInput KeyDown/KeyUp, NOT OS physical input", "rendered_layouts":layouts,"viewport":format!("{viewport:?}"),"prompt_state":format!("{:?}",s.prompt.state),"cwd":s.prompt.cwd,"exit":s.prompt.last_exit_code,"vt":s.vt.snapshot().plain_text(),"pending":s.pending.as_ref().map(|p|&p.command),"work_status":format!("{:?}",s.work_status),"write_attempts":s.ssh.as_ref().map(|l|l.write_attempt_count()),"history_rows":rows.len(),"history_records":rows,"credential_present":self.provider_settings.credential.is_some()});
            self.write_acceptance_stamp(name,&serde_json::to_string_pretty(&data).unwrap());
        }
    }

    fn write_acceptance_stamp(&self, name: &str, body: &str) {
        if let Some(dir) = acceptance_dir() {
            let stamps = dir.join("stamps");
            if std::fs::create_dir_all(&stamps).is_ok() {
                let _ = std::fs::write(stamps.join(name), body);
            }
        }
    }

    fn write_acceptance_status(&self, kind: &str, body: &str) {
        write_status_file(kind, body);
    }
}

fn write_status_file(kind: &str, body: &str) {
    if let Some(dir) = acceptance_dir() {
        if std::fs::create_dir_all(&dir).is_ok() {
            let _ = std::fs::write(dir.join("status.txt"), format!("{kind}\n{body}\n"));
        }
    }
    eprintln!("[acceptance-drive] {kind}: {body}");
}

#[cfg(test)]
mod tests {
    use super::{parse_script, Step};
    use omnipanel_app_core::terminal_settings::CursorStyle;

    #[test]
    fn parse_script_covers_copy_on_select_and_settings_ops() {
        let steps = parse_script(
            r#"
# isolated acceptance
wait_connected 15000
stamp connected
pty_write_line echo hello
wait_ms 20
open_settings
draft_cursor_style underline
draft_cursor_blink off
draft_scrollback 5000
draft_copy_on_select on
draft_history_persist off
stamp_cursor blink-a
seed_clipboard sentinel
select_text_and_release hello
stamp_clipboard clip
commandbar_submit echo hist
stamp_history_count after
cancel_settings
save_settings
done
"#,
        )
        .unwrap();
        assert_eq!(
            steps,
            vec![
                Step::WaitConnected(15_000),
                Step::Stamp("connected".into()),
                Step::PtyWriteLine("echo hello".into()),
                Step::WaitMs(20),
                Step::OpenSettings,
                Step::DraftCursorStyle(CursorStyle::Underline),
                Step::DraftCursorBlink(false),
                Step::DraftScrollback(5_000),
                Step::DraftCopyOnSelect(true),
                Step::DraftHistoryPersist(false),
                Step::StampCursor("blink-a".into()),
                Step::SeedClipboard("sentinel".into()),
                Step::SelectTextAndRelease("hello".into()),
                Step::StampClipboard("clip".into()),
                Step::CommandBarSubmit("echo hist".into()),
                Step::StampHistoryCount("after".into()),
                Step::CancelSettings,
                Step::SaveSettings,
                Step::Done,
            ]
        );
    }

    #[test]
    fn public_driver_rejects_external_provider_and_controls() {
        assert!(parse_script("public_protocol https://example.com/v1 public-text").is_err());
        assert!(parse_script("public_protocol http://127.0.0.1:1234/v1 real-model").is_err());
        assert!(parse_script("public_protocol http://127.0.0.1:1234/v1 public-text\nterminal_type how does this work\nterminal_key enter\nwait_ai done\nstamp_ai pure").is_ok());
        assert!(parse_script("terminal_key ctrl-v").is_err());
    }
    #[test]
    fn parse_script_rejects_unknown_and_bad_stamp() {
        assert!(parse_script("explode now\n").is_err());
        assert!(parse_script("stamp ../escape\n").is_err());
        assert!(parse_script("draft_cursor_style italic\n").is_err());
    }
}
