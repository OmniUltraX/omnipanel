//! Actual GPUI history entrypoints, backed by the extracted official SQL service.
use super::NativeApp;
use crate::{terminal_controls::action_button, theme};
use gpui_kit::component::button::Button;
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::prelude::*;
use gpui_kit::*;
use omnipanel_app_core::ai::TerminalInputMode;
use omnipanel_app_core::terminal_history::{
    TerminalHistoryBlockRecord, TerminalHistoryStore, command_history_index,
};
use omnipanel_app_core::{ShellRunState, TabId};

fn history_button(id: &'static str, label: &'static str, cx: &App) -> Button {
    action_button(id, label, false, cx)
        .debug_selector(move || id.to_string())
        .tab_stop(true)
}

pub(super) struct HistoryUiState {
    pub store: Option<TerminalHistoryStore>,
    pub error: Option<String>,
    pub open: bool,
    pub query: Entity<InputState>,
    pub tab: Option<TabId>,
    pub connection: String,
    pub scope: String,
    pub rows: Vec<TerminalHistoryBlockRecord>,
    pub sessions: Vec<(String, u32)>,
    pub selected: usize,
    pub confirm: Option<&'static str>,
    pub scroll: ScrollHandle,
}
impl HistoryUiState {
    pub fn new(root: &std::path::Path, window: &mut Window, cx: &mut Context<NativeApp>) -> Self {
        let (store, error) =
            match TerminalHistoryStore::open(&root.join("terminal-history.sqlite3")) {
                Ok(s) => (Some(s), None),
                Err(e) => (None, Some(format!("终端历史不可用：{e}"))),
            };
        Self {
            store,
            error,
            open: false,
            query: cx.new(|cx| {
                InputState::new(window, cx).placeholder("搜索本会话命令 · 支持缩写/模糊匹配")
            }),
            tab: None,
            connection: String::new(),
            scope: String::new(),
            rows: Vec::new(),
            sessions: Vec::new(),
            selected: 0,
            confirm: None,
            scroll: ScrollHandle::new(),
        }
    }
}
impl NativeApp {
    pub(super) fn subscribe_history(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let input = self.history.query.clone();
        cx.subscribe_in(&input, window, |this, _, event: &InputEvent, _, cx| {
            if this.history.open && matches!(event, InputEvent::Change) {
                this.history.selected = 0;
                this.history.confirm = None;
                this.reload_history(cx);
            }
        })
        .detach();
    }
    pub(super) fn history_idle(&self) -> bool {
        self.term().is_some_and(|s| {
            let plain = s.vt.snapshot().plain_text();
            let line = omnipanel_app_core::input_line_at_pty(&s.prompt, &plain, &s.typed_line);
            s.connected()
                && !s.alt_screen
                && s.prompt.state == ShellRunState::Idle
                && s.prompt.may_route_nl(false, &plain, &line)
                && s.pending.is_none()
                && !s.work_status.can_stop()
        })
    }
    pub(super) fn open_history(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.history_idle() {
            self.status =
                "历史入口仅在可信空闲提示符启用；运行中/TUI 的 Ctrl+R 仍交给前台程序。".into();
            cx.notify();
            return;
        }
        let s = self.term().unwrap();
        let scope = s.history_session_id.clone();
        let connection = s.connection_id.clone();
        self.history.tab = self.active_id();
        self.history.scope = scope;
        self.history.connection = connection;
        self.history.open = true;
        self.history.confirm = None;
        self.history.selected = 0;
        self.toolbar_menu_open = false;
        self.history
            .query
            .update(cx, |input, cx| input.set_value("", window, cx));
        self.reload_history(cx);
        self.history
            .query
            .read(cx)
            .focus_handle(cx)
            .focus(window, cx);
        cx.notify();
    }
    pub(super) fn close_history(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.history.open = false;
        self.history.confirm = None;
        self.history.tab = None;
        self.restore_terminal_key_focus(window, cx);
        cx.notify();
    }
    pub(super) fn reload_history(&mut self, cx: &mut Context<Self>) {
        let Some(store) = self.history.store.as_ref() else {
            return;
        };
        let result = (|| {
            Ok::<_, omnipanel_app_core::terminal_history::HistoryError>((
                store.terminal_history_load_session(&self.history.scope)?,
                store.native_sessions(&self.history.connection)?,
            ))
        })();
        match result {
            Ok((rows, sessions)) => {
                self.history.rows =
                    command_history_index(&rows, &self.history.query.read(cx).value());
                self.history.sessions = sessions;
                self.history.selected = self
                    .history
                    .selected
                    .min(self.history.rows.len().saturating_sub(1));
                self.history.scroll.scroll_to_item(self.history.selected);
            }
            Err(err) => self.history.error = Some(format!("终端历史读取失败：{err}")),
        }
        cx.notify();
    }
    /// Called only AFTER a successful real PTY command submission/approved write.
    pub(super) fn record_history(&mut self, id: TabId, command: &str) {
        // Official terminalHistoryPersist: when off, do not write new rows;
        // existing records remain until the user clears them.
        if !self.settings.applied.history_persist {
            return;
        }
        let Some(s) = self.sessions.get(&id) else {
            return;
        };
        let Some(store) = self.history.store.as_ref() else {
            return;
        };
        match store.record_submitted_id(
            &s.history_session_id,&s.connection_id,command,s.prompt.cwd.as_deref().unwrap_or("")
        ) {
            Ok(record) => {if let Some(s)=self.sessions.get_mut(&id){s.submitted_history_id=record;}},
            Err(err) => {
                let msg=format!("终端历史保存失败（命令已发送）：{err}");
                self.history.error=Some(msg.clone());self.error=Some(msg.into());
            }
        }
    }
    pub(super) fn browse_history(&mut self, up: bool, window: &mut Window, cx: &mut Context<Self>) {
        let Some(s) = self.term() else { return };
        let sid = s.history_session_id.clone();
        let Some(store) = self.history.store.as_ref() else {
            return;
        };
        let records = match store.terminal_history_load_session(&sid) {
            Ok(x) => x,
            Err(e) => {
                self.error = Some(format!("终端历史读取失败：{e}").into());
                return;
            }
        };
        let items: Vec<String> = command_history_index(&records, "")
            .into_iter()
            .map(|r| r.command)
            .collect();
        let current = self.command_input.read(cx).value().to_string();
        let Some(s) = self.term_mut() else { return };
        let next = if up {
            s.history_browse.up(&items, &current)
        } else {
            s.history_browse.down(&items)
        };
        if let Some(value) = next {
            s.command_draft = value.clone();
            self.command_input
                .update(cx, |input, cx| input.set_value(value, window, cx));
            cx.notify();
        }
    }
    pub(super) fn handle_history_keys(
        &mut self,
        event: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.provider_settings.open
            || self.settings.open
            || self.add_dialog_open
            || self.auth_dialog_tab.is_some()
            || self.hostkey_pending.is_some()
            || self.search.open
            || !self.showing_terminal()
        {
            return;
        }
        let ks = &event.keystroke;
        let key = ks.key.as_str();
        if self.history.open {
            if key == "escape" {
                self.close_history(window, cx);
                cx.stop_propagation();
                return;
            }
            if key == "enter"
                && !ks.modifiers.shift
                && self
                    .history
                    .query
                    .read(cx)
                    .focus_handle(cx)
                    .is_focused(window)
            {
                self.choose_history(window, cx);
                cx.stop_propagation();
                return;
            }
            let up = key == "up";
            let down = key == "down" || (ks.modifiers.control && key.eq_ignore_ascii_case("r"));
            if up || down {
                let n = self.history.rows.len();
                if n > 0 {
                    self.history.selected = if up {
                        (self.history.selected + n - 1) % n
                    } else {
                        (self.history.selected + 1) % n
                    };
                    self.history.scroll.scroll_to_item(self.history.selected);
                    cx.notify();
                }
                cx.stop_propagation();
            }
            return;
        }
        // Don't steal shell/TUI reverse-search or any credential field's input.
        if ks.modifiers.control
            && !ks.modifiers.alt
            && !ks.modifiers.shift
            && key.eq_ignore_ascii_case("r")
            && self.history_idle()
        {
            self.open_history(window, cx);
            cx.stop_propagation();
            return;
        }
        if self
            .term()
            .is_some_and(|s| s.input_mode == TerminalInputMode::External)
            && self
                .command_input
                .read(cx)
                .focus_handle(cx)
                .is_focused(window)
            && !ks.modifiers.control
            && !ks.modifiers.alt
            && matches!(key, "up" | "down")
        {
            self.browse_history(key == "up", window, cx);
            cx.stop_propagation();
        }
    }
    /// Explicitly fills the real shell draft, NEVER writes Enter or executes.
    pub(super) fn choose_history(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.history.tab != self.active_id() || !self.history_idle() {
            self.history.error = Some("当前会话已变化或不再空闲，未填入终端。".into());
            cx.notify();
            return;
        }
        let Some(row) = self.history.rows.get(self.history.selected).cloned() else {
            return;
        };
        if !self
            .history
            .sessions
            .iter()
            .any(|(s, _)| s == &row.session_id)
            || row.session_id != self.history.scope
        {
            return;
        }
        let Some(s) = self.term_mut() else { return };
        let mut bytes = vec![0x01, 0x0b];
        bytes.extend_from_slice(row.command.as_bytes());
        let Some(link) = s.ssh.as_ref() else { return };
        if let Err(e) = link.write(&bytes) {
            self.history.error = Some(format!("历史命令填入失败：{e}"));
            cx.notify();
            return;
        }
        s.input_mode = TerminalInputMode::Interactive;
        s.typed_line = row.command;
        s.utf8_buf.clear();
        self.status = "已填入直通终端草稿，未执行；检查后按 Enter 才会提交。".into();
        self.close_history(window, cx);
    }
    fn delete_history_selection(&mut self, cx: &mut Context<Self>) {
        if let Some(row) = self.history.rows.get(self.history.selected) {
            if let Some(store) = self.history.store.as_ref() {
                if let Err(e) = store.terminal_history_remove_block(&self.history.scope, &row.id) {
                    self.history.error = Some(format!("删除失败：{e}"));
                }
            }
        }
        if let Some(s) = self.term_mut() {
            s.history_browse.reset();
        }
        self.reload_history(cx);
    }
    fn clear_history(&mut self, all: bool, cx: &mut Context<Self>) {
        let target = if all { "all" } else { "session" };
        if self.history.confirm != Some(target) {
            self.history.confirm = Some(target);
            cx.notify();
            return;
        }
        if let Some(store) = self.history.store.as_ref() {
            let result = if all {
                store.terminal_history_clear_all()
            } else {
                store.terminal_history_clear_session(&self.history.scope)
            };
            if let Err(e) = result {
                self.history.error = Some(format!("清空失败：{e}"));
            }
        }
        for s in self.sessions.values_mut() {
            s.history_browse.reset();
        }
        self.history.confirm = None;
        self.reload_history(cx);
    }
    pub(super) fn render_history(&self, cx: &mut Context<Self>) -> AnyElement {
        let mut list = div()
            .id("history-list")
            .h(px(240.))
            .min_h(px(80.))
            .overflow_y_scroll()
            .track_scroll(&self.history.scroll)
            .flex()
            .flex_col();
        for (i, row) in self.history.rows.iter().enumerate() {
            list = list.child(
                div()
                    .id(ElementId::Name(format!("history-row-{i}").into()))
                    .debug_selector(move || format!("history-row-{i}"))
                    .flex_shrink_0()
                    .min_h(px(36.))
                    .px(px(8.))
                    .py(px(6.))
                    .cursor_pointer()
                    .hover(|d| d.bg(theme::surface_hover()))
                    .when(i == self.history.selected, |d| d.bg(theme::accent_soft()))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.history.selected = i;
                        cx.notify();
                    }))
                    .child(
                        div()
                            .text_size(px(12.))
                            .font_family(theme::MONO_FONT)
                            .child(row.command.clone()),
                    ),
            );
        }
        if self.history.rows.is_empty() {
            list = list.child(
                div()
                    .p(px(8.))
                    .child("本会话无匹配命令（不读取 shell history，也不记录未执行请求）"),
            );
        }
        let mut scopes = div()
            .id("history-scopes")
            .max_h(px(64.))
            .overflow_y_scroll()
            .flex()
            .flex_col()
            .gap(px(2.));
        let current = self
            .term()
            .map(|s| s.history_session_id.as_str())
            .unwrap_or("");
        let mut sessions = self.history.sessions.clone();
        if !sessions.iter().any(|(s, _)| s == current) {
            sessions.insert(0, (current.to_owned(), 0));
        }
        for (i, (sid, count)) in sessions.into_iter().enumerate() {
            let label = if sid == current {
                format!("当前会话 · {count} 条")
            } else {
                format!("同连接已存会话 {} · {count} 条", i + 1)
            };
            let selected = sid == self.history.scope;
            scopes = scopes.child(
                div()
                    .id(ElementId::Name(format!("history-scope-{i}").into()))
                    .debug_selector(move || format!("history-scope-{i}"))
                    .cursor_pointer()
                    .text_size(px(11.))
                    .px(px(6.))
                    .py(px(2.))
                    .when(selected, |d| d.bg(theme::accent_soft()))
                    .child(label)
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.history.scope = sid.clone();
                        this.history.selected = 0;
                        this.history.confirm = None;
                        this.reload_history(cx);
                    })),
            );
        }
        let panel = div()
            .id("history-panel")
            .w(px(580.))
            .max_w_full()
            .max_h_full()
            .overflow_y_scroll()
            .p(px(16.))
            .rounded(px(8.))
            .bg(theme::surface_elevated())
            .border_1()
            .border_color(theme::border())
            .flex()
            .flex_col()
            .gap(px(8.))
            .child(div().text_size(px(15.)).child("命令历史 · 真实持久化"))
            .child(div().text_size(px(11.)).child(format!(
                "仅此连接：{} · 不合并其他连接；默认会话跨重启保留历史",
                self.terminal_connection_title(&self.history.connection)
            )))
            .child(scopes)
            .child(
                div()
                    .id("history-query-wrap")
                    .debug_selector(|| "history-query".to_owned())
                    .child(Input::new(&self.history.query)),
            )
            .child(div().text_size(px(11.)).child(format!(
                "{} 条匹配 · ↑↓/Ctrl+R 浏览 · Enter 填入草稿（不执行）· Esc 关闭",
                self.history.rows.len()
            )))
            .child(list)
            .when_some(self.history.error.clone(), |d, error| {
                d.child(div().text_color(theme::danger()).child(error))
            })
            .child(
                div()
                    .flex()
                    .flex_row()
                    .gap(px(6.))
                    .child(
                        history_button("history-fill", "填入终端（不执行）", cx)
                            .on_click(cx.listener(|this, _, w, cx| this.choose_history(w, cx))),
                    )
                    .child(
                        history_button("history-delete", "删除选中记录", cx).on_click(
                            cx.listener(|this, _, _, cx| this.delete_history_selection(cx)),
                        ),
                    )
                    .child(
                        history_button(
                            "history-clear-session",
                            if self.history.confirm == Some("session") {
                                "确认清空此会话"
                            } else {
                                "清空此会话"
                            },
                            cx,
                        )
                        .on_click(cx.listener(|this, _, _, cx| this.clear_history(false, cx))),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_row()
                    .gap(px(6.))
                    .child(
                        history_button(
                            "history-clear-all",
                            if self.history.confirm == Some("all") {
                                "再次确认：所有连接历史"
                            } else {
                                "清空全部连接历史…"
                            },
                            cx,
                        )
                        .on_click(cx.listener(|this, _, _, cx| this.clear_history(true, cx))),
                    )
                    .child(
                        history_button("history-close", "关闭", cx)
                            .on_click(cx.listener(|this, _, w, cx| this.close_history(w, cx))),
                    ),
            );
        div()
            .id("history-overlay")
            .absolute()
            .inset_0()
            .top(px(30.))
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .flex()
            .items_center()
            .justify_center()
            .bg(theme::scrim())
            .child(panel)
            .into_any_element()
    }
}
