//! 设计系统 v1：浮层与反馈控件（Menu / Popover / Dialog / Toast）。
//!
//! 状态模型（[`MenuState`]、[`DialogModel`]、[`ToastQueue`]）与渲染分离：
//! - 状态模型可在无头测试中直接演进；
//! - 渲染函数只读状态 + 回调，不持有全局单例，便于模块独立组合。

use std::rc::Rc;

use gpui_kit::component::Selectable;
use gpui_kit::component::popover::Popover;
use gpui_kit::prelude::*;
use gpui_kit::*;

use crate::tokens as theme;

// ---------------------------------------------------------------------------
// Popover
// ---------------------------------------------------------------------------

/// 设计系统默认风格的浮层：白底、多端边界翻转、点击外部关闭。
/// 传入触发器（任意可选中元素）与内容构造闭包即可。
pub fn popover(
    id: impl Into<ElementId>,
    trigger: impl Selectable + IntoElement + 'static,
    content: impl Fn(&mut Window, &mut App) -> AnyElement + 'static,
) -> Popover {
    let content = Rc::new(content);
    Popover::new(id)
        .trigger(trigger)
        .arrow(true)
        .appearance(true)
        .content(move |_state, window, cx| content(window, cx))
}

// ---------------------------------------------------------------------------
// Menu
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MenuItem {
    pub id: SharedString,
    pub label: SharedString,
    pub shortcut: Option<SharedString>,
    pub disabled: bool,
    pub checked: bool,
    pub danger: bool,
}

impl MenuItem {
    pub fn new(id: impl Into<SharedString>, label: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            shortcut: None,
            disabled: false,
            checked: false,
            danger: false,
        }
    }

    pub fn shortcut(mut self, shortcut: impl Into<SharedString>) -> Self {
        self.shortcut = Some(shortcut.into());
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    pub fn checked(mut self, checked: bool) -> Self {
        self.checked = checked;
        self
    }

    pub fn danger(mut self) -> Self {
        self.danger = true;
        self
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MenuRow {
    Item(MenuItem),
    Separator,
}

impl From<MenuItem> for MenuRow {
    fn from(item: MenuItem) -> Self {
        Self::Item(item)
    }
}

/// 菜单状态：键盘上下移动只落在可用项上，确认返回选中项 id。
#[derive(Clone, Debug, Default)]
pub struct MenuState {
    open: bool,
    rows: Vec<MenuRow>,
    selected: Option<usize>,
}

impl MenuState {
    pub fn new(rows: impl IntoIterator<Item = MenuRow>) -> Self {
        Self {
            open: false,
            rows: rows.into_iter().collect(),
            selected: None,
        }
    }

    pub fn is_open(&self) -> bool {
        self.open
    }

    pub fn open(&mut self) {
        self.open = true;
        self.selected = self.first_enabled_index();
    }

    pub fn close(&mut self) {
        self.open = false;
        self.selected = None;
    }

    pub fn toggle(&mut self) {
        if self.open {
            self.close();
        } else {
            self.open();
        }
    }

    pub fn rows(&self) -> &[MenuRow] {
        &self.rows
    }

    pub fn selected(&self) -> Option<usize> {
        self.selected
    }

    pub fn set_selected(&mut self, index: Option<usize>) {
        self.selected = index.filter(|&i| self.is_enabled(i));
    }

    fn is_enabled(&self, index: usize) -> bool {
        matches!(self.rows.get(index), Some(MenuRow::Item(item)) if !item.disabled)
    }

    fn enabled_indices(&self) -> Vec<usize> {
        self.rows
            .iter()
            .enumerate()
            .filter_map(|(index, row)| match row {
                MenuRow::Item(item) if !item.disabled => Some(index),
                _ => None,
            })
            .collect()
    }

    fn first_enabled_index(&self) -> Option<usize> {
        self.enabled_indices().into_iter().next()
    }

    /// 在可用项之间循环移动选择（跳过禁用项与分隔线）。
    pub fn move_selection(&mut self, delta: isize) {
        let enabled = self.enabled_indices();
        if enabled.is_empty() {
            self.selected = None;
            return;
        }
        let current = self
            .selected
            .and_then(|index| enabled.iter().position(|&i| i == index));
        let next = match current {
            Some(pos) => (pos as isize + delta).rem_euclid(enabled.len() as isize) as usize,
            None if delta >= 0 => 0,
            None => enabled.len() - 1,
        };
        self.selected = Some(enabled[next]);
    }

    pub fn confirm(&mut self) -> Option<SharedString> {
        let index = self.selected?;
        match self.rows.get(index) {
            Some(MenuRow::Item(item)) if !item.disabled => Some(item.id.clone()),
            _ => None,
        }
    }
}

/// 菜单面板渲染（放在 Popover 内容或调用方的浮层容器里）。
/// 点击可用项会回调其 id。
pub fn menu_panel(
    id: &'static str,
    state: &MenuState,
    on_pick: impl Fn(&SharedString, &ClickEvent, &mut Window, &mut App) + 'static,
) -> Stateful<Div> {
    let on_pick: Rc<dyn Fn(&SharedString, &ClickEvent, &mut Window, &mut App)> =
        Rc::new(on_pick);
    let mut panel = div()
        .id(ElementId::Name(format!("{id}-menu").into()))
        .flex()
        .flex_col()
        .min_w(px(180.))
        .p(px(theme::SP_1))
        .rounded(px(theme::RADIUS))
        .border_1()
        .border_color(theme::border())
        .bg(theme::surface_elevated());

    for (index, row) in state.rows().iter().enumerate() {
        match row {
            MenuRow::Separator => {
                panel = panel.child(
                    div()
                        .my(px(theme::SP_1))
                        .h(px(1.))
                        .bg(theme::border())
                        .flex_shrink_0(),
                );
            }
            MenuRow::Item(item) => {
                let selected = state.selected() == Some(index);
                let mut row_div = div()
                    .id(ElementId::Name(format!("{id}-menu-{index}").into()))
                    .h(px(26.))
                    .px(px(theme::SP_2))
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(px(theme::SP_2))
                    .rounded(px(theme::RADIUS))
                    .text_size(px(theme::FONT_SIZE_SM))
                    .text_color(if item.disabled {
                        theme::meta()
                    } else if item.danger {
                        theme::danger()
                    } else {
                        theme::fg()
                    });
                if selected {
                    row_div = row_div.bg(theme::accent_soft());
                } else if !item.disabled {
                    row_div = row_div.hover(|s| s.bg(theme::surface_hover()));
                }
                if item.checked {
                    row_div = row_div.child(
                        div()
                            .w(px(12.))
                            .text_color(theme::accent())
                            .child("✓"),
                    );
                }
                row_div = row_div.child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .child(item.label.clone()),
                );
                if let Some(shortcut) = item.shortcut.clone() {
                    row_div = row_div.child(
                        div()
                            .flex_shrink_0()
                            .text_size(px(theme::FONT_SIZE_XS))
                            .text_color(theme::meta())
                            .child(shortcut),
                    );
                }
                if !item.disabled {
                    let cb = on_pick.clone();
                    let item_id = item.id.clone();
                    row_div = row_div
                        .cursor_pointer()
                        .on_click(move |ev, window, cx| cb(&item_id, ev, window, cx));
                }
                panel = panel.child(row_div);
            }
        }
    }

    panel
}

// ---------------------------------------------------------------------------
// Dialog
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DialogModel {
    pub title: SharedString,
    pub body: SharedString,
    pub confirm_label: SharedString,
    pub cancel_label: Option<SharedString>,
    pub danger: bool,
}

impl DialogModel {
    pub fn new(title: impl Into<SharedString>, body: impl Into<SharedString>) -> Self {
        Self {
            title: title.into(),
            body: body.into(),
            confirm_label: "确认".into(),
            cancel_label: Some("取消".into()),
            danger: false,
        }
    }

    pub fn confirm_label(mut self, label: impl Into<SharedString>) -> Self {
        self.confirm_label = label.into();
        self
    }

    pub fn cancel_label(mut self, label: impl Into<SharedString>) -> Self {
        self.cancel_label = Some(label.into());
        self
    }

    pub fn no_cancel(mut self) -> Self {
        self.cancel_label = None;
        self
    }

    pub fn danger(mut self) -> Self {
        self.danger = true;
        self
    }
}

/// 模态对话框：半透明遮罩 + 居中卡片。调用方负责根据状态挂载。
pub fn dialog_overlay(
    id: &'static str,
    model: &DialogModel,
    on_confirm: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    on_cancel: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> Stateful<Div> {
    let mut actions = div().flex().flex_row().justify_end().gap(px(theme::SP_2));
    if let Some(label) = &model.cancel_label {
        let on_cancel = Rc::new(on_cancel);
        actions = actions.child(
            div()
                .id(ElementId::Name(format!("{id}-cancel").into()))
                .h(px(28.))
                .px(px(12.))
                .flex()
                .items_center()
                .rounded(px(theme::RADIUS))
                .border_1()
                .border_color(theme::border())
                .bg(theme::surface_elevated())
                .text_size(px(theme::FONT_SIZE_SM))
                .text_color(theme::fg_2())
                .cursor_pointer()
                .hover(|s| s.bg(theme::surface_hover()))
                .on_click(move |ev, window, cx| on_cancel(ev, window, cx))
                .child(label.clone()),
        );
    }
    let on_confirm = Rc::new(on_confirm);
    let confirm_bg = if model.danger {
        theme::danger()
    } else {
        theme::accent()
    };
    actions = actions.child(
        div()
            .id(ElementId::Name(format!("{id}-confirm").into()))
            .h(px(28.))
            .px(px(12.))
            .flex()
            .items_center()
            .rounded(px(theme::RADIUS))
            .bg(confirm_bg)
            .text_size(px(theme::FONT_SIZE_SM))
            .text_color(rgb(0xffffff))
            .cursor_pointer()
            .on_click(move |ev, window, cx| on_confirm(ev, window, cx))
            .child(model.confirm_label.clone()),
    );

    div()
        .id(ElementId::Name(format!("{id}-dialog-overlay").into()))
        .absolute()
        .inset_0()
        .size_full()
        .flex()
        .items_center()
        .justify_center()
        .bg(hsla(0.0, 0.0, 0.0, 0.45))
        .child(
            div()
                .id(ElementId::Name(format!("{id}-dialog").into()))
                .w(px(theme::DIALOG_W))
                .max_w(px(theme::DIALOG_W))
                .flex()
                .flex_col()
                .rounded(px(theme::RADIUS))
                .border_1()
                .border_color(theme::border())
                .bg(theme::surface_elevated())
                .p(px(theme::SP_3))
                .gap(px(theme::SP_3))
                .child(
                    div()
                        .text_size(px(theme::FONT_SIZE))
                        .text_color(theme::fg())
                        .child(model.title.clone()),
                )
                .child(
                    div()
                        .text_size(px(theme::FONT_SIZE_SM))
                        .text_color(theme::muted())
                        .child(model.body.clone()),
                )
                .child(actions),
        )
}

// ---------------------------------------------------------------------------
// Toast
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ToastKind {
    Info,
    Success,
    Warn,
    Danger,
}

impl ToastKind {
    /// 返回 `(强调色, 图标字符)`。
    pub fn style(self) -> (Rgba, &'static str) {
        match self {
            Self::Info => (theme::accent(), "i"),
            Self::Success => (rgb(0x1f8a46), "✓"),
            Self::Warn => (theme::warn(), "!"),
            Self::Danger => (theme::danger(), "×"),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ToastEntry {
    pub id: u64,
    pub kind: ToastKind,
    pub text: SharedString,
}

/// 有界通知队列：超过容量时最旧的条目先出队。
#[derive(Debug)]
pub struct ToastQueue {
    next_id: u64,
    capacity: usize,
    entries: Vec<ToastEntry>,
}

impl Default for ToastQueue {
    fn default() -> Self {
        Self::new(4)
    }
}

impl ToastQueue {
    pub fn new(capacity: usize) -> Self {
        Self {
            next_id: 1,
            capacity: capacity.max(1),
            entries: Vec::new(),
        }
    }

    pub fn push(&mut self, kind: ToastKind, text: impl Into<SharedString>) -> u64 {
        let id = self.next_id;
        self.next_id += 1;
        if self.entries.len() >= self.capacity {
            self.entries.remove(0);
        }
        self.entries.push(ToastEntry {
            id,
            kind,
            text: text.into(),
        });
        id
    }

    pub fn dismiss(&mut self, id: u64) -> bool {
        let before = self.entries.len();
        self.entries.retain(|entry| entry.id != id);
        self.entries.len() != before
    }

    pub fn clear(&mut self) {
        self.entries.clear();
    }

    pub fn entries(&self) -> &[ToastEntry] {
        &self.entries
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }
}

/// 右上角 toast 堆栈渲染（绝对定位宿主；空列表返回空容器）。
pub fn toast_stack(
    id: &'static str,
    entries: &[ToastEntry],
    on_dismiss: impl Fn(u64, &ClickEvent, &mut Window, &mut App) + 'static,
) -> Stateful<Div> {
    let on_dismiss: Rc<dyn Fn(u64, &ClickEvent, &mut Window, &mut App)> = Rc::new(on_dismiss);
    let mut stack = div()
        .id(ElementId::Name(format!("{id}-toasts").into()))
        .absolute()
        .top(px(theme::SP_3))
        .right(px(theme::SP_3))
        .flex()
        .flex_col()
        .gap(px(theme::SP_2));

    for entry in entries {
        let (tone, glyph) = entry.kind.style();
        let entry_id = entry.id;
        let cb = on_dismiss.clone();
        stack = stack.child(
            div()
                .id(ElementId::Name(format!("{id}-toast-{}", entry.id).into()))
                .w(px(280.))
                .px(px(theme::SP_3))
                .py(px(theme::SP_2))
                .flex()
                .flex_row()
                .items_center()
                .gap(px(theme::SP_2))
                .rounded(px(theme::RADIUS))
                .border_1()
                .border_color(theme::border())
                .bg(theme::surface_elevated())
                .text_size(px(theme::FONT_SIZE_SM))
                .child(
                    div()
                        .w(px(16.))
                        .h(px(16.))
                        .flex()
                        .items_center()
                        .justify_center()
                        .rounded(px(8.))
                        .bg(tone)
                        .text_color(rgb(0xffffff))
                        .text_size(px(theme::FONT_SIZE_XS))
                        .child(glyph),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .text_color(theme::fg())
                        .child(entry.text.clone()),
                )
                .child(
                    div()
                        .id(ElementId::Name(format!("{id}-toast-{}-close", entry.id).into()))
                        .w(px(18.))
                        .h(px(18.))
                        .flex()
                        .items_center()
                        .justify_center()
                        .cursor_pointer()
                        .text_color(theme::meta())
                        .hover(|s| s.text_color(theme::fg()))
                        .on_click(move |ev, window, cx| cb(entry_id, ev, window, cx))
                        .child("×"),
                ),
        );
    }

    stack
}

#[cfg(test)]
mod tests {
    use super::{
        DialogModel, MenuItem, MenuRow, MenuState, ToastKind, ToastQueue,
    };

    #[test]
    fn menu_skips_disabled_rows_and_wraps() {
        let mut menu = MenuState::new([
            MenuRow::Item(MenuItem::new("copy", "复制")),
            MenuRow::Separator,
            MenuRow::Item(MenuItem::new("paste", "粘贴").disabled(true)),
            MenuRow::Item(MenuItem::new("clear", "清屏")),
        ]);
        assert!(!menu.is_open());
        menu.open();
        assert_eq!(menu.selected(), Some(0));
        menu.move_selection(1);
        assert_eq!(menu.selected(), Some(3), "disabled row and separator are skipped");
        menu.move_selection(1);
        assert_eq!(menu.selected(), Some(0), "wraps around");
        menu.move_selection(-1);
        assert_eq!(menu.selected(), Some(3), "wraps backwards");
        assert_eq!(menu.confirm().as_deref(), Some("clear"));
        menu.close();
        assert!(!menu.is_open());
        assert!(menu.confirm().is_none());
    }

    #[test]
    fn menu_with_only_disabled_items_has_no_selection() {
        let mut menu = MenuState::new([
            MenuRow::Item(MenuItem::new("a", "A").disabled(true)),
            MenuRow::Item(MenuItem::new("b", "B").disabled(true)),
        ]);
        menu.open();
        assert_eq!(menu.selected(), None);
        menu.move_selection(1);
        assert_eq!(menu.selected(), None);
        assert!(menu.confirm().is_none());
    }

    #[test]
    fn dialog_builder_defaults_and_overrides() {
        let dialog = DialogModel::new("删除连接", "此操作不可撤销").danger().confirm_label("删除");
        assert_eq!(dialog.title.as_ref(), "删除连接");
        assert_eq!(dialog.confirm_label.as_ref(), "删除");
        assert_eq!(dialog.cancel_label.as_deref(), Some("取消"));
        assert!(dialog.danger);
        let simple = DialogModel::new("t", "b").no_cancel();
        assert!(simple.cancel_label.is_none());
    }

    #[test]
    fn toast_queue_is_bounded_and_dismisses_by_id() {
        let mut queue = ToastQueue::new(2);
        let a = queue.push(ToastKind::Info, "a");
        let b = queue.push(ToastKind::Success, "b");
        assert_eq!(queue.entries().len(), 2);
        let c = queue.push(ToastKind::Danger, "c");
        assert_eq!(queue.entries().len(), 2, "oldest evicted");
        assert_eq!(queue.entries()[0].id, b);
        assert_eq!(queue.entries()[1].id, c);
        assert!(!queue.dismiss(a), "already evicted");
        assert!(queue.dismiss(b));
        assert_eq!(queue.entries().len(), 1);
        assert_eq!(queue.entries()[0].id, c);
        queue.clear();
        assert!(queue.is_empty());
    }

    #[test]
    fn toast_kinds_use_semantic_colors() {
        let (info, _) = ToastKind::Info.style();
        assert_eq!(info, crate::tokens::accent());
        let (danger, _) = ToastKind::Danger.style();
        assert_eq!(danger, crate::tokens::danger());
    }
}