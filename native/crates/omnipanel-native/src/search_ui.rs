//! Actual GPUI feed-search entrypoints. Matches current visible document text,
//! not a decorative bar and not the Ctrl+R command-history index.
use super::NativeApp;
use crate::terminal_document::{DocumentBlock, reflow_history};
use crate::{terminal_controls::action_button, terminal_presentation, theme};
use gpui_kit::component::Disableable;
use gpui_kit::component::button::Button;
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::prelude::*;
use gpui_kit::*;
use omnipanel_app_core::ai::TerminalInputMode;
use omnipanel_app_core::feed_search::{
    FeedKindFilter, FeedSearchFilters, FeedSearchMatch, FeedUnitKind, VisibleSearchUnit,
    list_feed_search_matches, plain_span_cells, wrap_focus_index,
};
use omnipanel_app_core::{AiTimelineTurn, tui_takes_full_pane};
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

fn search_button(id: &'static str, label: &'static str, cx: &App) -> Button {
    action_button(id, label, false, cx)
        .debug_selector(move || id.to_string())
        .tab_stop(true)
}

pub(super) struct SearchUiState {
    pub open: bool,
    pub query: Entity<InputState>,
    pub filters: FeedSearchFilters,
    pub matches: Vec<FeedSearchMatch>,
    pub focus_index: usize,
    pub bounds: Rc<RefCell<HashMap<String, Bounds<Pixels>>>>,
    pub current_id: Option<String>,
    pub pending_scroll: bool,
}

impl SearchUiState {
    pub fn new(window: &mut Window, cx: &mut Context<NativeApp>) -> Self {
        Self {
            open: false,
            query: cx
                .new(|cx| InputState::new(window, cx).placeholder("查找当前终端/文档可见内容")),
            filters: FeedSearchFilters::default(),
            matches: Vec::new(),
            focus_index: 0,
            bounds: Rc::new(RefCell::new(HashMap::new())),
            current_id: None,
            pending_scroll: false,
        }
    }

    pub fn query_focused(&self, window: &Window, cx: &App) -> bool {
        self.open && self.query.read(cx).focus_handle(cx).is_focused(window)
    }
}

pub(super) fn visible_ai_card_text(turn: &AiTimelineTurn) -> String {
    let mut parts = Vec::new();
    if !turn.user_text.is_empty() && !turn.user_echoed {
        parts.push(turn.user_text.clone());
    }
    if let Some(notice) = &turn.notice {
        parts.push(notice.clone());
    }
    let label = turn.thinking_label(false);
    if !label.is_empty() {
        parts.push(label.to_string());
    }
    if turn.thinking_expanded && !turn.thinking.is_empty() {
        parts.push(turn.thinking.clone());
    }
    let reply = if turn.command.is_some() { &turn.preface } else { &turn.followup };
    if !reply.is_empty() { parts.push(reply.clone()); }
    if let Some(command) = &turn.command {
        parts.push(command.clone());
    }
    parts.join("\n")
}

pub(super) fn visible_followup_text(turn: &AiTimelineTurn) -> String {
    let mut parts = vec![terminal_presentation::result_summary(turn)];
    if !turn.followup.is_empty() { parts.push(turn.followup.clone()); }
    if turn.details_expanded {
        for (label, text) in terminal_presentation::execution_detail_sections(turn) {
            parts.push(format!("{label}\n{text}"));
        }
    }
    parts.join("\n")
}

impl NativeApp {
    pub(super) fn visible_search_units(&self) -> Vec<VisibleSearchUnit> {
        let Some(sess) = self.term() else {
            return Vec::new();
        };
        if tui_takes_full_pane(sess.alt_screen, sess.prompt.blocks_nl_ai()) {
            // Alt-screen / busy / TUI owns the full pane. The ephemeral grid is
            // not the document feed and is not searched here.
            return Vec::new();
        }
        let mut units = Vec::new();
        let cols = sess.term_cols as usize;
        for (index, block) in sess.document.blocks.iter().enumerate() {
            match block {
                DocumentBlock::Pty(snapshot) => {
                    let snapshot = reflow_history(snapshot, cols);
                    let text = snapshot.plain_text();
                    if text.trim().is_empty() {
                        continue;
                    }
                    units.push(VisibleSearchUnit {
                        id: format!("pty-{index}"),
                        kind: FeedUnitKind::Shell,
                        failed: false,
                        text,
                    });
                }
                DocumentBlock::Ai(turn) => {
                    if let Some(turn) = sess.ai_timeline.get(*turn) {
                        units.push(VisibleSearchUnit {
                            id: format!("ai-{index}"),
                            kind: FeedUnitKind::Ai,
                            failed: turn.result.as_ref().is_some_and(|r| r.exit_code != 0),
                            text: visible_ai_card_text(turn),
                        });
                    }
                }
                DocumentBlock::Followup(turn) => {
                    if let Some(turn) = sess.ai_timeline.get(*turn) {
                        units.push(VisibleSearchUnit {
                            id: format!("followup-{index}"),
                            kind: FeedUnitKind::Ai,
                            failed: turn.result.as_ref().is_some_and(|r| r.exit_code != 0),
                            text: visible_followup_text(turn),
                        });
                    }
                }
            }
        }
        let live = sess
            .document
            .live(&sess.vt.document_snapshot_from(sess.document.live_start()));
        let text = live.plain_text();
        if !text.trim().is_empty() {
            units.push(VisibleSearchUnit {
                id: "live".into(),
                kind: FeedUnitKind::Shell,
                failed: false,
                text,
            });
        }
        units
    }

    pub(super) fn subscribe_search(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let input = self.search.query.clone();
        cx.subscribe_in(&input, window, |this, _, event: &InputEvent, _, cx| {
            if this.search.open && matches!(event, InputEvent::Change) {
                this.search.filters.query = this.search.query.read(cx).value().to_string();
                this.reload_search(true, cx);
            }
        })
        .detach();
    }

    pub(super) fn document_search_available(&self) -> bool {
        self.showing_terminal()
            && self
                .term()
                .is_some_and(|s| !tui_takes_full_pane(s.alt_screen, s.prompt.blocks_nl_ai()))
    }

    pub(super) fn close_search_if_tui(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.search.open && !self.document_search_available() {
            self.close_search(window, cx);
        }
    }

    pub(super) fn open_search(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.document_search_available() {
            self.status =
                "查找仅用于当前文档流。前台 TUI/运行中程序仍占用键盘，Ctrl+F 不会被拦截。".into();
            cx.notify();
            return;
        }
        if self.history.open {
            self.close_history(window, cx);
        }
        self.search.open = true;
        self.toolbar_menu_open = false;
        let value = self.search.query.read(cx).value().to_string();
        self.search
            .query
            .update(cx, |input, cx| input.set_value(value, window, cx));
        self.search
            .query
            .read(cx)
            .focus_handle(cx)
            .focus(window, cx);
        self.reload_search(true, cx);
        cx.notify();
    }

    pub(super) fn close_search(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.search.open = false;
        self.search.filters = FeedSearchFilters::default();
        self.search.matches.clear();
        self.search.focus_index = 0;
        self.search.current_id = None;
        self.search.pending_scroll = false;
        self.search.bounds.borrow_mut().clear();
        self.search
            .query
            .update(cx, |input, cx| input.set_value("", window, cx));
        self.push_terminal_snapshot(cx);
        self.restore_terminal_key_focus(window, cx);
        cx.notify();
    }

    pub(super) fn reload_search(&mut self, jump_first: bool, cx: &mut Context<Self>) {
        self.search.filters.query = self.search.query.read(cx).value().to_string();
        self.search.matches =
            list_feed_search_matches(&self.visible_search_units(), &self.search.filters);
        if jump_first || self.search.focus_index >= self.search.matches.len() {
            self.search.focus_index = 0;
        }
        self.search.current_id = self
            .search
            .matches
            .get(self.search.focus_index)
            .map(|m| m.unit_id.clone());
        self.push_terminal_snapshot(cx);
        if jump_first && self.search.filters.is_filtering() {
            self.scroll_search_match();
        }
        cx.notify();
    }

    pub(super) fn step_search(&mut self, delta: isize, cx: &mut Context<Self>) {
        if let Some(index) = wrap_focus_index(
            self.search.focus_index as isize + delta,
            self.search.matches.len(),
        ) {
            self.search.focus_index = index;
            self.search.current_id = self.search.matches.get(index).map(|m| m.unit_id.clone());
            self.push_terminal_snapshot(cx);
            self.scroll_search_match();
            cx.notify();
        }
    }

    pub(super) fn scroll_search_match(&mut self) {
        self.search.pending_scroll = true;
        let Some(id) = self.search.current_id.clone() else {
            return;
        };
        let Some(sess) = self.term() else {
            return;
        };
        let Some(bounds) = self.search.bounds.borrow().get(&id).copied() else {
            return;
        };
        let viewport = sess.document_scroll.bounds();
        if viewport.size.height <= px(0.) {
            return;
        }
        let row = self
            .current_search_cells(&id)
            .first()
            .map(|(r, _)| *r)
            .unwrap_or(0);
        let match_top =
            bounds.origin.y + px(theme::SP_2) + px(row as f32 * self.typography.cell_height);
        let match_bottom = match_top + px(self.typography.cell_height);
        let pad = viewport.size.height * 0.18;
        let top_gap = match_top - viewport.origin.y;
        let bottom_gap = match_bottom - (viewport.origin.y + viewport.size.height);
        let mut offset = sess.document_scroll.offset();
        if top_gap < pad {
            offset.y += pad - top_gap;
        } else if bottom_gap > -px(8.) {
            offset.y -= bottom_gap + px(8.);
        } else {
            self.search.pending_scroll = false;
            return;
        }
        let max_y = sess.document_scroll.max_offset().y;
        offset.y = offset.y.clamp(-max_y, px(0.));
        sess.document_scroll.set_offset(point(px(0.), offset.y));
        self.search.pending_scroll = false;
    }

    pub(super) fn current_search_cells(&self, unit_id: &str) -> Vec<(usize, usize)> {
        let Some(m) = self
            .search
            .matches
            .get(self.search.focus_index)
            .filter(|m| m.unit_id == unit_id && m.end > m.start)
        else {
            return Vec::new();
        };
        let Some(unit) = self
            .visible_search_units()
            .into_iter()
            .find(|u| u.id == unit_id)
        else {
            return Vec::new();
        };
        let lines: Vec<String> = unit.text.split('\n').map(str::to_string).collect();
        plain_span_cells(&lines, m.start, m.end)
    }

    pub(super) fn handle_search_keys(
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
            || self.history.open
            || !self.showing_terminal()
        {
            return;
        }
        let ks = &event.keystroke;
        let key = ks.key.as_str();
        let find = ks.modifiers.control
            && !ks.modifiers.alt
            && !ks.modifiers.shift
            && key.eq_ignore_ascii_case("f");
        if self.search.open {
            if key == "escape" {
                self.close_search(window, cx);
                cx.stop_propagation();
                return;
            }
            if key == "enter" && self.search.query_focused(window, cx) {
                self.step_search(if ks.modifiers.shift { -1 } else { 1 }, cx);
                cx.stop_propagation();
                return;
            }
            if find {
                self.open_search(window, cx);
                cx.stop_propagation();
            }
            return;
        }
        if find {
            if self.document_search_available() {
                self.open_search(window, cx);
                cx.stop_propagation();
            }
            // Busy/TUI: do not consume Ctrl+F; the foreground program keeps it.
        }
    }

    pub(super) fn register_search_bounds(&self, id: String) -> impl IntoElement {
        let bounds = self.search.bounds.clone();
        canvas(
            move |rect, _, _| {
                bounds.borrow_mut().insert(id.clone(), rect);
            },
            |_, _, _, _| {},
        )
        .absolute()
        .inset_0()
        .size_full()
    }

    pub(super) fn render_search_bar(&self, cx: &mut Context<Self>) -> AnyElement {
        let count = self.search.matches.len();
        let label = if count == 0 {
            "无匹配".to_string()
        } else {
            format!("{}/{}", self.search.focus_index + 1, count)
        };
        let kind = self.search.filters.kind;
        let failed = self.search.filters.failed_only;
        let chip = |id: &'static str, title: &'static str, active: bool| {
            div()
                .id(id)
                .debug_selector(move || id.to_string())
                .px(px(8.))
                .py(px(2.))
                .rounded(px(3.))
                .cursor_pointer()
                .hover(|d| d.bg(theme::surface_hover()))
                .when(active, |d| d.bg(theme::accent_soft()))
                .border_1()
                .border_color(if active {
                    theme::accent()
                } else {
                    theme::border()
                })
                .text_size(px(11.))
                .child(title)
        };
        div()
            .id("feed-search-bar")
            .debug_selector(|| "feed-search-bar".into())
            .flex_shrink_0()
            .w_full()
            .px(px(8.))
            .py(px(4.))
            .bg(theme::bg())
            .border_b_1()
            .border_color(theme::border())
            .flex()
            .flex_col()
            .gap(px(4.))
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(px(6.))
                    .child(
                        div()
                            .id("feed-search-query-wrap")
                            .debug_selector(|| "feed-search-query".into())
                            .flex_1()
                            .min_w_0()
                            .child(Input::new(&self.search.query)),
                    )
                    .child(
                        div()
                            .id("feed-search-count")
                            .debug_selector(|| "feed-search-count".into())
                            .min_w(px(56.))
                            .text_size(px(11.))
                            .text_color(theme::muted())
                            .child(label),
                    )
                    .child(
                        search_button("feed-search-prev", "上一个", cx)
                            .disabled(count == 0)
                            .on_click(cx.listener(|this, _, _, cx| this.step_search(-1, cx))),
                    )
                    .child(
                        search_button("feed-search-next", "下一个", cx)
                            .disabled(count == 0)
                            .on_click(cx.listener(|this, _, _, cx| this.step_search(1, cx))),
                    )
                    .child(search_button("feed-search-close", "关闭", cx).on_click(
                        cx.listener(|this, _, window, cx| this.close_search(window, cx)),
                    )),
            )
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(px(6.))
                    .child(
                        chip("feed-search-kind-all", "全部", kind == FeedKindFilter::All).on_click(
                            cx.listener(|this, _, _, cx| {
                                this.search.filters.kind = FeedKindFilter::All;
                                this.reload_search(true, cx);
                            }),
                        ),
                    )
                    .child(
                        chip(
                            "feed-search-kind-shell",
                            "终端",
                            kind == FeedKindFilter::Shell,
                        )
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.search.filters.kind = FeedKindFilter::Shell;
                            this.reload_search(true, cx);
                        })),
                    )
                    .child(
                        chip("feed-search-kind-ai", "AI", kind == FeedKindFilter::Ai).on_click(
                            cx.listener(|this, _, _, cx| {
                                this.search.filters.kind = FeedKindFilter::Ai;
                                this.reload_search(true, cx);
                            }),
                        ),
                    )
                    .child(
                        chip("feed-search-failed", "仅失败", failed).on_click(cx.listener(
                            |this, _, _, cx| {
                                this.search.filters.failed_only = !this.search.filters.failed_only;
                                this.reload_search(true, cx);
                            },
                        )),
                    )
                    .child(div().text_size(px(10.)).text_color(theme::muted()).child(
                        "Enter 下一个 · Shift+Enter 上一个 · Esc 关闭 · 与 Ctrl+R 命令历史分开",
                    )),
            )
            .into_any_element()
    }
}
