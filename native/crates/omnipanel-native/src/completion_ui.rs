//! Native command-bar vertical slice of official 0.8.58 picker. Tab opens;
//! arrows choose; Tab/Enter ONLY fill draft; Esc dismisses. No PTY reference.
use super::NativeApp;
use crate::theme;
use gpui_kit::prelude::*;
use gpui_kit::*;
use omnipanel_app_core::{TabId, ai::TerminalInputMode, command_completion as completion};
use std::{path::PathBuf, time::Duration};
const PAGE: usize = 8;
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Stamp {
    tab: TabId,
    generation: u64,
    serial: u64,
    context: completion::Context,
    scope: Option<PathBuf>,
}
pub(super) struct CompletionUiState {
    pub open: bool,
    pub rows: Vec<completion::Candidate>,
    pub selected: usize,
    pub message: String,
    pub scope: Option<PathBuf>,
    pub stamp: Option<Stamp>,
    serial: u64,
    task: Option<Task<()>>,
    subscription: Option<Subscription>,
    pub enter_latch: bool,
    pub consumed_key: Option<Keystroke>,
}
impl CompletionUiState {
    pub fn new() -> Self {
        Self {
            open: false,
            rows: vec![],
            selected: 0,
            message: String::new(),
            scope: std::env::var_os("OMNIPANEL_NATIVE_COMPLETION_ROOT").map(PathBuf::from),
            stamp: None,
            serial: 0,
            task: None,
            subscription: None,
            enter_latch: false,
            consumed_key: None,
        }
    }
}
impl NativeApp {
    pub(super) fn subscribe_completion(&mut self, window: &Window, cx: &mut Context<Self>) {
        let owner = cx.entity().downgrade();
        let own_window = window.window_handle();
        // Raw capture occurs AFTER SDK actions: Root consumes Tab before it.
        // Use the sanctioned pre-binding interceptor, scoped to this window and
        // the actual command field. Never intercept terminal/TUI or credentials.
        self.completion.subscription = Some(cx.intercept_keystrokes(move |event, window, cx| {
            if window.window_handle() != own_window {
                return;
            }
            let key = KeyDownEvent {
                keystroke: event.keystroke.clone(),
                is_held: false,
                prefer_character_input: false,
            };
            let _ = owner.update(cx, |this, cx| {
                this.completion.consumed_key = None;
                if this.handle_completion_keys(&key, window, cx) {
                    this.completion.consumed_key = Some(key.keystroke.clone());
                }
            });
        }));
    }
    fn completion_allowed(&self) -> bool {
        self.showing_terminal()
            && self.command_bar_ready()
            && !self.settings.open
            && !self.provider_settings.open
            && !self.add_dialog_open
            && self.auth_dialog_tab.is_none()
            && self.hostkey_pending.is_none()
            && !self.history.open
            && !self.search.open
            && self
                .term()
                .is_some_and(|s| s.input_mode == TerminalInputMode::External)
    }
    pub(super) fn reconcile_completion(&mut self, window: &Window, cx: &mut Context<Self>) {
        if !self.completion.open {
            return;
        }
        if !self.completion_allowed()
            || !self
                .command_input
                .read(cx)
                .focus_handle(cx)
                .is_focused(window)
        {
            self.dismiss_completion();
            return;
        }
        if self.completion.stamp.as_ref().is_some_and(|stamp| {
            self.active_id() != Some(stamp.tab)
                || self.term().is_none_or(|s| s.generation != stamp.generation)
                || stamp.scope != self.completion.scope
                || self.completion_context(cx).as_ref() != Some(&stamp.context)
        }) {
            // Keep the empty picker as a no-submit barrier: an Enter intended
            // for a stale suggestion must not suddenly become shell execution.
            self.completion.rows.clear();
            self.completion.stamp = None;
            self.completion.task = None;
            self.completion.message = "会话/cwd/光标已变化；旧候选作废，Esc 保留草稿".into();
        }
    }
    pub(super) fn dismiss_completion(&mut self) {
        self.completion.open = false;
        self.completion.stamp = None;
        self.completion.rows.clear();
        self.completion.task = None;
        self.completion.serial = self.completion.serial.wrapping_add(1);
    }
    fn completion_context(&self, cx: &App) -> Option<completion::Context> {
        let session = self.term()?;
        // Only a known LocalShell connection can enter LocalFS. Unknown and SSH
        // IDs remain remote, even when their cwd happens to match a local path.
        let local = self
            .connections
            .get(&session.connection_id)
            .is_some_and(|c| matches!(c.kind, omnipanel_app_core::ConnectionKind::Local));
        Some(completion::Context {
            input: self.command_input.read(cx).value().to_string(),
            cursor: self.command_input.read(cx).cursor(),
            cwd: session.prompt.cwd.clone().unwrap_or_default(),
            local,
        })
    }
    pub(super) fn refresh_completion(&mut self, cx: &mut Context<Self>) {
        if !self.completion.open {
            return;
        }
        if !self.completion_allowed() {
            self.dismiss_completion();
            cx.notify();
            return;
        }
        let Some(context) = self.completion_context(cx) else {
            return;
        };
        use omnipanel_app_core::commandbar::{CommandBarIntent, commandbar_intent};
        if !matches!(
            commandbar_intent(&context.input),
            CommandBarIntent::Shell(_) | CommandBarIntent::Empty
        ) {
            self.completion.rows.clear();
            self.completion.stamp = None;
            self.completion.task = None;
            self.completion.message = "AI / Plan 输入不作 Shell 补全；Esc 保留草稿".into();
            cx.notify();
            return;
        }
        let session = self.term().unwrap();
        let saved = self
            .history
            .store
            .as_ref()
            .map(|s| s.terminal_history_load_session(&session.history_session_id));
        let (records, history_error) = match saved {
            Some(Ok(rows)) => (rows, None),
            Some(Err(e)) => (vec![], Some(format!("历史不可用：{e}"))),
            None => (vec![], Some("历史存储不可用".into())),
        };
        let generation = session.generation;
        let tab = self.active_id().unwrap();
        self.completion.serial = self.completion.serial.wrapping_add(1);
        let stamp = Stamp {
            tab,
            generation,
            serial: self.completion.serial,
            context: context.clone(),
            scope: self.completion.scope.clone(),
        };
        self.completion.task = None;
        self.completion.stamp = Some(stamp.clone());
        self.completion.selected = 0;
        self.completion.rows = completion::synchronous(&context, &records);
        self.completion.message =
            history_error.unwrap_or_else(|| "Tab / Enter 仅填草稿 · Esc 关闭 · ← → 翻页".into());
        if completion::path_request(&context).is_some() {
            if !context.local {
                self.completion.message =
                    "SSH 路径补全未迁移（SFTP unsupported）；不读取 LocalFS".into();
            } else {
                self.completion.message = "读取真实 cwd 候选…（仅显式范围内，不递归）".into();
                let scope = self.completion.scope.clone();
                let background = cx.background_executor().clone();
                // Like seqRef in the official hook: delayed response must match
                // tab + PTY generation + input + cursor + cwd + refresh serial.
                self.completion.task = Some(cx.spawn(async move |owner, cx| {
                    background.timer(Duration::from_millis(80)).await;
                    let result = background
                        .spawn(async move { completion::paths(&context, scope.as_deref()) })
                        .await;
                    let _ = owner.update(cx, |this, cx| this.publish_completion(stamp, result, cx));
                }));
            }
        }
        cx.notify();
    }
    pub(super) fn publish_completion(
        &mut self,
        stamp: Stamp,
        result: Result<Vec<completion::Candidate>, String>,
        cx: &mut Context<Self>,
    ) {
        if !self.completion.open
            || self.completion.stamp.as_ref() != Some(&stamp)
            || self.active_id() != Some(stamp.tab)
            || !self.completion_allowed()
            || self.term().is_none_or(|s| s.generation != stamp.generation)
            || stamp.scope != self.completion.scope
            || self.completion_context(cx).as_ref() != Some(&stamp.context)
        {
            return;
        }
        match result {
            Ok(paths) => {
                self.completion.rows =
                    completion::merge(self.completion.rows.clone().into_iter().chain(paths));
                self.completion.message = if self.completion.rows.is_empty() {
                    "无匹配路径；Enter / Tab 不提交，Esc 保留草稿".into()
                } else {
                    "真实路径 · Tab / Enter 仅填草稿 · Esc 关闭 · ← → 翻页".into()
                };
            }
            Err(message) => self.completion.message = message,
        }
        self.completion.selected = self
            .completion
            .selected
            .min(self.completion.rows.len().saturating_sub(1));
        cx.notify();
    }
    fn choose_completion(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(stamp) = self.completion.stamp.clone() else {
            return;
        };

        if !self.completion_allowed()
            || self.active_id() != Some(stamp.tab)
            || self.term().is_none_or(|s| s.generation != stamp.generation)
            || stamp.scope != self.completion.scope
            || self.completion_context(cx).as_ref() != Some(&stamp.context)
        {
            self.dismiss_completion();
            cx.notify();
            return;
        }
        let Some(candidate) = self.completion.rows.get(self.completion.selected).cloned() else {
            return;
        };
        let Some((value, cursor)) = completion::apply(&stamp.context.input, &candidate) else {
            return;
        };
        self.dismiss_completion(); // before InputEvent::Change; never reopen/submit
        if let Some(session) = self.term_mut() {
            session.command_draft = value.clone();
            session.history_browse.edit(&value);
        }
        self.command_input.update(cx, |input, cx| {
            input.set_value(value.clone(), window, cx);
            // This SDK Position uses Unicode scalar columns; cursor() uses bytes.
            let prefix = &value[..cursor];
            let row = prefix.chars().filter(|c| *c == '\n').count() as u32;
            let col = prefix
                .rsplit('\n')
                .next()
                .unwrap_or_default()
                .chars()
                .count() as u32;
            input.set_cursor_position(
                gpui_kit::component::input::Position::new(row, col),
                window,
                cx,
            );
        });
        self.command_input
            .read(cx)
            .focus_handle(cx)
            .focus(window, cx);
        self.status = "补全仅填入命令栏草稿；未执行、未写PTY或历史。再次明确提交才执行。".into();
        cx.notify();
    }
    pub(super) fn handle_completion_keys(
        &mut self,
        event: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let k = &event.keystroke;

        if k.key != "enter" {
            self.completion.enter_latch = false;
        }
        if k.key == "enter"
            && self.completion.enter_latch
            && self
                .command_input
                .read(cx)
                .focus_handle(cx)
                .is_focused(window)
        {
            cx.stop_propagation();
            return true;
        }
        if !self.completion_allowed() {
            if self.completion.open {
                self.dismiss_completion();
                cx.notify();
            }
            return false;
        }
        if !self
            .command_input
            .read(cx)
            .focus_handle(cx)
            .is_focused(window)
        {
            return false;
        }
        if k.modifiers.control && matches!(k.key.as_str(), "r" | "f") {
            self.dismiss_completion();
            return false; // existing history/find handlers own these
        }
        if k.modifiers.control || k.modifiers.alt || k.modifiers.platform {
            return false;
        }
        if !self.completion.open {
            if k.key != "tab" {
                return false;
            }
            self.completion.open = true;
            self.refresh_completion(cx);
            cx.stop_propagation();
            return true;
        }
        let count = self.completion.rows.len();
        match k.key.as_str() {
            "escape" => self.dismiss_completion(),
            "up" | "down" => {
                if count > 0 {
                    let delta = if k.key == "up" { count - 1 } else { 1 };
                    self.completion.selected = (self.completion.selected + delta) % count;
                }
            }
            "left" if count > 0 => {
                self.completion.selected =
                    (self.completion.selected / PAGE).saturating_sub(1) * PAGE
            }
            "right" if count > 0 => {
                self.completion.selected =
                    ((self.completion.selected / PAGE + 1).min((count - 1) / PAGE)) * PAGE
            }
            "left" | "right" => {}
            "enter" if k.modifiers.shift => return false,
            "tab" if k.modifiers.shift => {
                if count > 0 {
                    self.completion.selected = (self.completion.selected + count - 1) % count
                }
            }
            "tab" | "enter" => {
                self.choose_completion(window, cx);
                if k.key == "enter" {
                    self.completion.enter_latch = true;
                }
            } // even empty: swallow, no execution
            _ => return false,
        }
        cx.notify();
        cx.stop_propagation();
        true
    }
    pub(super) fn render_completion(&self, cx: &mut Context<Self>) -> AnyElement {
        let state = &self.completion;
        let start = (state.selected / PAGE) * PAGE;
        let mut panel = div()
            .id("command-completion")
            .debug_selector(|| "command-completion".into())
            .absolute()
            .bottom(px(44.))
            .left(px(8.))
            .right(px(8.))
            .p(px(8.))
            .border_1()
            .border_color(theme::border())
            .rounded_md()
            .bg(theme::surface_elevated())
            .shadow_md()
            .flex()
            .flex_col()
            .gap(px(3.))
            .child(div().text_size(px(11.)).truncate().child(format!(
                "补全 {}/{} · {}",
                if state.rows.is_empty() {
                    0
                } else {
                    state.selected + 1
                },
                state.rows.len(),
                state.message
            )));
        for (i, row) in state.rows.iter().enumerate().skip(start).take(PAGE) {
            let selected = i == state.selected;
            let element = div()
                .id(("completion-row", i))
                .debug_selector(move || format!("completion-row-{i}"))
                .px(px(8.))
                .py(px(4.))
                .h(px(27.))
                .truncate()
                .rounded_sm()
                .cursor_pointer()
                .when(selected, |d| d.bg(theme::accent_soft()))
                .child(format!(
                    "{}   {} · {}",
                    row.label, row.source, row.description
                ))
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |this, _, window, cx| {
                        this.completion.selected = i;
                        this.choose_completion(window, cx);
                        cx.stop_propagation();
                    }),
                );
            panel = panel.child(element);
        }
        panel.into_any_element()
    }
}
