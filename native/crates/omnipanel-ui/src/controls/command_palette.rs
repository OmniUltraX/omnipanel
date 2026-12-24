//! 设计系统 v1：命令面板（CommandPalette）。
//!
//! [`CommandPaletteState`] 持有条目、查询词与选中位置，负责过滤/排序/导航；
//! [`command_palette_overlay`] 按当前状态渲染遮罩 + 搜索框 + 结果列表。
//! 条目由调用方注入（例如 `app-core` 的 `CommandRegistry` 命令），UI 层不依赖业务 crate。

use std::rc::Rc;

use gpui_kit::prelude::*;
use gpui_kit::*;

use crate::tokens as theme;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PaletteEntry {
    pub id: SharedString,
    pub label: SharedString,
    pub group: Option<SharedString>,
    pub keywords: Vec<String>,
    pub shortcut: Option<SharedString>,
    pub disabled: bool,
}

impl PaletteEntry {
    pub fn new(id: impl Into<SharedString>, label: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            group: None,
            keywords: Vec::new(),
            shortcut: None,
            disabled: false,
        }
    }

    pub fn group(mut self, group: impl Into<SharedString>) -> Self {
        self.group = Some(group.into());
        self
    }

    pub fn keywords<I, S>(mut self, keywords: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        self.keywords = keywords.into_iter().map(Into::into).collect();
        self
    }

    pub fn shortcut(mut self, shortcut: impl Into<SharedString>) -> Self {
        self.shortcut = Some(shortcut.into());
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
}

/// 模糊子序列匹配：返回 `Some(紧凑度得分)`，字符按顺序出现即可。
fn subsequence_score(haystack: &str, needle: &str) -> Option<i32> {
    if needle.is_empty() {
        return Some(0);
    }
    let mut chars = haystack.chars();
    let mut gaps = 0i32;
    let mut last_match: Option<usize> = None;
    for (pos, needle_ch) in needle.chars().enumerate() {
        let mut found = None;
        for (offset, hay_ch) in chars.by_ref().enumerate() {
            let absolute = last_match.map(|l| l + 1).unwrap_or(0) + offset;
            if hay_ch == needle_ch {
                found = Some(absolute);
                break;
            }
        }
        let absolute = found?;
        if let Some(prev) = last_match {
            gaps += (absolute.saturating_sub(prev + 1)) as i32;
        } else {
            gaps += absolute as i32;
        }
        last_match = Some(absolute);
        let _ = pos;
    }
    Some(200 - gaps.min(150))
}

/// 返回匹配得分（越高越靠前），不匹配返回 `None`。
pub fn score_entry(entry: &PaletteEntry, query: &str) -> Option<i32> {
    let query = query.trim().to_lowercase();
    if query.is_empty() {
        return Some(0);
    }
    let label = entry.label.to_lowercase();
    if label == query {
        return Some(1000);
    }
    if label.starts_with(&query) {
        return Some(900 - (label.chars().count() as i32 - query.chars().count() as i32).min(50));
    }
    if label.contains(&query) {
        return Some(800);
    }
    if entry
        .group
        .as_ref()
        .is_some_and(|g| g.to_lowercase().contains(&query))
    {
        return Some(600);
    }
    for keyword in &entry.keywords {
        let keyword = keyword.to_lowercase();
        if keyword == query {
            return Some(700);
        }
        if keyword.starts_with(&query) {
            return Some(650);
        }
        if keyword.contains(&query) {
            return Some(550);
        }
    }
    subsequence_score(&label, &query)
}

#[derive(Clone, Debug, Default)]
pub struct CommandPaletteState {
    entries: Vec<PaletteEntry>,
    query: String,
    selected: usize,
    open: bool,
}

impl CommandPaletteState {
    pub fn new(entries: impl IntoIterator<Item = PaletteEntry>) -> Self {
        Self {
            entries: entries.into_iter().collect(),
            query: String::new(),
            selected: 0,
            open: false,
        }
    }

    pub fn entries(&self) -> &[PaletteEntry] {
        &self.entries
    }

    pub fn set_entries(&mut self, entries: impl IntoIterator<Item = PaletteEntry>) {
        self.entries = entries.into_iter().collect();
        self.selected = 0;
    }

    pub fn is_open(&self) -> bool {
        self.open
    }

    pub fn open(&mut self) {
        self.open = true;
        self.query.clear();
        self.selected = 0;
    }

    pub fn open_with_query(&mut self, query: impl Into<String>) {
        self.open = true;
        self.query = query.into();
        self.selected = 0;
    }

    pub fn close(&mut self) {
        self.open = false;
        self.selected = 0;
    }

    pub fn query(&self) -> &str {
        &self.query
    }

    pub fn set_query(&mut self, query: impl Into<String>) {
        self.query = query.into();
        self.selected = 0;
    }

    /// 过滤并按得分降序返回（同分保持原顺序）。
    pub fn filtered(&self) -> Vec<&PaletteEntry> {
        let mut scored: Vec<(usize, i32, &PaletteEntry)> = self
            .entries
            .iter()
            .enumerate()
            .filter_map(|(index, entry)| {
                score_entry(entry, &self.query).map(|score| (index, score, entry))
            })
            .collect();
        scored.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
        scored.into_iter().map(|(_, _, entry)| entry).collect()
    }

    /// 当前选中项在过滤结果中的位置（越界时返回 `None`）。
    pub fn selected_position(&self) -> Option<usize> {
        let len = self.filtered().len();
        (self.selected < len).then_some(self.selected)
    }

    fn enabled_positions(&self) -> Vec<usize> {
        self.filtered()
            .iter()
            .enumerate()
            .filter_map(|(pos, entry)| (!entry.disabled).then_some(pos))
            .collect()
    }

    /// 在可用结果之间循环移动选中位置。
    pub fn move_selection(&mut self, delta: isize) {
        let enabled = self.enabled_positions();
        if enabled.is_empty() {
            self.selected = 0;
            return;
        }
        let current = enabled.iter().position(|&pos| pos == self.selected);
        let next = match current {
            Some(pos) => (pos as isize + delta).rem_euclid(enabled.len() as isize) as usize,
            None if delta >= 0 => 0,
            None => enabled.len() - 1,
        };
        self.selected = enabled[next];
    }

    /// 确认当前项：返回 id 并关闭面板；禁用项或无结果时返回 `None`。
    pub fn confirm(&mut self) -> Option<SharedString> {
        if !self.open {
            return None;
        }
        let selected = self.filtered().get(self.selected).copied()?;
        if selected.disabled {
            return None;
        }
        let id = selected.id.clone();
        self.close();
        Some(id)
    }

    pub fn selected_id(&self) -> Option<SharedString> {
        self.filtered()
            .get(self.selected)
            .filter(|entry| !entry.disabled)
            .map(|entry| entry.id.clone())
    }
}

/// 命令面板遮罩：顶部居中面板（最大高度 360）。点击条目回调其 id。
pub fn command_palette_overlay(
    id: &'static str,
    state: &CommandPaletteState,
    on_pick: impl Fn(&SharedString, &ClickEvent, &mut Window, &mut App) + 'static,
) -> Stateful<Div> {
    let on_pick: Rc<dyn Fn(&SharedString, &ClickEvent, &mut Window, &mut App)> = Rc::new(on_pick);
    let filtered = state.filtered();
    let selected_pos = state.selected_position();

    let query_row = div()
        .px(px(theme::SP_3))
        .py(px(theme::SP_2))
        .flex()
        .flex_row()
        .items_center()
        .gap(px(theme::SP_2))
        .border_b_1()
        .border_color(theme::border())
        .child(
            div()
                .text_color(theme::meta())
                .child("⌕"),
        )
        .child(
            div()
                .flex_1()
                .min_w_0()
                .truncate()
                .text_size(px(theme::FONT_SIZE))
                .text_color(if state.query().is_empty() {
                    theme::meta()
                } else {
                    theme::fg()
                })
                .child(if state.query().is_empty() {
                    SharedString::from("输入命令或搜索…")
                } else {
                    SharedString::from(state.query().to_string())
                }),
        );

    let mut list = div()
        .id(ElementId::Name(format!("{id}-palette-list").into()))
        .flex()
        .flex_col()
        .max_h(px(360.))
        .overflow_hidden()
        .p(px(theme::SP_1));

    if filtered.is_empty() {
        list = list.child(
            div()
                .px(px(theme::SP_3))
                .py(px(theme::SP_6))
                .flex()
                .justify_center()
                .text_size(px(theme::FONT_SIZE_SM))
                .text_color(theme::muted())
                .child("没有匹配的命令"),
        );
    } else {
        for (position, entry) in filtered.iter().enumerate() {
            let selected = selected_pos == Some(position);
            let mut row = div()
                .id(ElementId::Name(format!("{id}-palette-{position}").into()))
                .h(px(30.))
                .px(px(theme::SP_2))
                .flex()
                .flex_row()
                .items_center()
                .gap(px(theme::SP_2))
                .rounded(px(theme::RADIUS))
                .text_size(px(theme::FONT_SIZE_SM))
                .text_color(if entry.disabled {
                    theme::meta()
                } else {
                    theme::fg()
                });
            if selected {
                row = row.bg(theme::accent_soft());
            } else if !entry.disabled {
                row = row.hover(|s| s.bg(theme::surface_hover()));
            }
            if let Some(group) = &entry.group {
                row = row.child(
                    div()
                        .flex_shrink_0()
                        .w(px(56.))
                        .truncate()
                        .text_size(px(theme::FONT_SIZE_XS))
                        .text_color(theme::meta())
                        .child(group.clone()),
                );
            }
            row = row.child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .child(entry.label.clone()),
            );
            if let Some(shortcut) = &entry.shortcut {
                row = row.child(
                    div()
                        .flex_shrink_0()
                        .text_size(px(theme::FONT_SIZE_XS))
                        .text_color(theme::meta())
                        .child(shortcut.clone()),
                );
            }
            if !entry.disabled {
                let cb = on_pick.clone();
                let entry_id = entry.id.clone();
                row = row
                    .cursor_pointer()
                    .on_click(move |ev, window, cx| cb(&entry_id, ev, window, cx));
            }
            list = list.child(row);
        }
    }

    let footer = div()
        .px(px(theme::SP_3))
        .py(px(theme::SP_1))
        .flex()
        .flex_row()
        .justify_between()
        .border_t_1()
        .border_color(theme::border())
        .text_size(px(theme::FONT_SIZE_XS))
        .text_color(theme::meta())
        .child("↑↓ 选择 · Enter 执行 · Esc 关闭")
        .child(format!("{} 项", filtered.len()));

    div()
        .id(ElementId::Name(format!("{id}-palette-overlay").into()))
        .absolute()
        .inset_0()
        .size_full()
        .flex()
        .flex_col()
        .items_center()
        .pt(px(64.))
        .bg(hsla(0.0, 0.0, 0.0, 0.35))
        .child(
            div()
                .id(ElementId::Name(format!("{id}-palette").into()))
                .w(px(520.))
                .max_w(px(520.))
                .flex()
                .flex_col()
                .rounded(px(theme::RADIUS))
                .border_1()
                .border_color(theme::border())
                .bg(theme::surface_elevated())
                .child(query_row)
                .child(list)
                .child(footer),
        )
}

#[cfg(test)]
mod tests {
    use super::{CommandPaletteState, PaletteEntry, score_entry};

    fn entries() -> Vec<PaletteEntry> {
        vec![
            PaletteEntry::new("terminal.open_ssh", "打开 SSH 终端")
                .group("终端")
                .keywords(["ssh", "terminal", "连接"])
                .shortcut("Ctrl+Shift+T"),
            PaletteEntry::new("database.query", "执行 SQL 查询")
                .group("数据库")
                .keywords(["sql", "query"]),
            PaletteEntry::new("settings.open", "打开设置")
                .group("设置")
                .keywords(["preferences", "config"])
                .shortcut("Ctrl+,"),
            PaletteEntry::new("disabled.cmd", "不可用命令").disabled(true),
        ]
    }

    #[test]
    fn empty_query_returns_all_in_original_order() {
        let state = CommandPaletteState::new(entries());
        let filtered = state.filtered();
        assert_eq!(filtered.len(), 4);
        assert_eq!(filtered[0].id.as_ref(), "terminal.open_ssh");
    }

    #[test]
    fn label_prefix_beats_contains_beats_keyword() {
        let e_prefix = PaletteEntry::new("a", "SQL 查询");
        let e_contains = PaletteEntry::new("b", "执行 SQL 查询");
        let e_keyword = PaletteEntry::new("c", "打开编辑器").keywords(["sql"]);
        assert!(score_entry(&e_prefix, "sql") > score_entry(&e_contains, "sql"));
        assert!(score_entry(&e_contains, "sql") > score_entry(&e_keyword, "sql"));
        assert!(
            score_entry(&e_keyword, "sql").unwrap()
                > score_entry(&PaletteEntry::new("d", "设置"), "sql").unwrap_or(i32::MIN)
        );
    }

    #[test]
    fn fuzzy_subsequence_matches_and_ranks_lower() {
        let entry = PaletteEntry::new("a", "打开 SSH 终端");
        assert!(score_entry(&entry, "打终").is_some(), "subsequence across label");
        assert!(score_entry(&entry, "zzz").is_none());
        let exact = PaletteEntry::new("b", "终端");
        assert!(score_entry(&exact, "终端").unwrap() > score_entry(&entry, "终端").unwrap());
    }

    #[test]
    fn keyboard_navigation_skips_disabled_and_wraps() {
        let mut state = CommandPaletteState::new(entries());
        state.open();
        state.set_query("命令");
        // 只有 disabled.cmd 命中 "命令"
        let filtered: Vec<_> = state.filtered().iter().map(|e| e.id.clone()).collect();
        assert_eq!(filtered.len(), 1);
        state.move_selection(1);
        assert_eq!(state.selected_id(), None, "disabled entry is not selectable");
        assert!(state.confirm().is_none());

        state.set_query("");
        state.move_selection(1);
        assert_eq!(state.selected_id().as_deref(), Some("database.query"));
        state.move_selection(1);
        assert_eq!(state.selected_id().as_deref(), Some("settings.open"));
        state.move_selection(1);
        assert_eq!(
            state.selected_id().as_deref(),
            Some("terminal.open_ssh"),
            "wraps past disabled entry to first enabled"
        );
        state.move_selection(-1);
        assert_eq!(state.selected_id().as_deref(), Some("settings.open"));
    }

    #[test]
    fn confirm_returns_selected_id_and_closes() {
        let mut state = CommandPaletteState::new(entries());
        state.open_with_query("ssh");
        let id = state.confirm().expect("selected entry");
        assert_eq!(id.as_ref(), "terminal.open_ssh");
        assert!(!state.is_open());
        assert!(state.confirm().is_none());
    }
}