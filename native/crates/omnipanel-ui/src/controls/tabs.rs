//! 设计系统 v1：标签栏（Tabs）。
//!
//! 纯展示控件：选中状态由调用方持有，点击通过回调返回索引。
//! 样式全部走 [`crate::tokens`] 语义令牌。

use std::rc::Rc;

use gpui_kit::prelude::*;
use gpui_kit::*;

use crate::tokens as theme;
use crate::widgets::{BadgeTone, badge};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TabItem {
    pub label: SharedString,
    pub badge: Option<SharedString>,
    pub disabled: bool,
}

impl TabItem {
    pub fn new(label: impl Into<SharedString>) -> Self {
        Self {
            label: label.into(),
            badge: None,
            disabled: false,
        }
    }

    pub fn badge(mut self, badge: impl Into<SharedString>) -> Self {
        self.badge = Some(badge.into());
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
}

/// 夹取选中索引到有效范围；空列表返回 0。
pub fn clamp_selection(selected: usize, len: usize) -> usize {
    if len == 0 {
        0
    } else {
        selected.min(len - 1)
    }
}

/// 横向标签栏：高度与侧栏标签条一致（`TABBAR_H`），选中项为强调色文字 +
/// 底部 1px 强调线 + 白底。
pub fn tabs(
    id: &'static str,
    items: impl IntoIterator<Item = TabItem>,
    selected: usize,
    on_select: impl Fn(usize, &ClickEvent, &mut Window, &mut App) + 'static,
) -> Stateful<Div> {
    let items: Vec<TabItem> = items.into_iter().collect();
    let selected = clamp_selection(selected, items.len());
    let on_select: Rc<dyn Fn(usize, &ClickEvent, &mut Window, &mut App)> = Rc::new(on_select);

    let mut row = div()
        .id(ElementId::Name(format!("{id}-tabs").into()))
        .h(px(theme::TABBAR_H))
        .flex_shrink_0()
        .flex()
        .flex_row()
        .items_center()
        .gap(px(2.))
        .px(px(theme::SP_1))
        .bg(theme::bg())
        .border_b_1()
        .border_color(theme::border());

    for (index, item) in items.into_iter().enumerate() {
        let active = index == selected;
        let disabled = item.disabled;
        let mut tab = div()
            .id(ElementId::Name(format!("{id}-tab-{index}").into()))
            .debug_selector({
                let id = id;
                move || format!("{id}-tab-{index}")
            })
            .h(px(theme::TABBAR_H - 1.))
            .px(px(10.))
            .flex()
            .flex_row()
            .items_center()
            .gap(px(6.))
            .rounded_t(px(theme::RADIUS))
            .text_size(px(theme::FONT_SIZE_SM))
            .text_color(if disabled {
                theme::meta()
            } else if active {
                theme::accent()
            } else {
                theme::fg_2()
            });

        if active {
            tab = tab
                .bg(theme::surface())
                .border_b_1()
                .border_color(theme::accent());
        } else if !disabled {
            tab = tab.hover(|s| s.bg(theme::surface_hover()));
        }

        if !disabled {
            let cb = on_select.clone();
            tab = tab
                .cursor_pointer()
                .on_click(move |ev, window, cx| cb(index, ev, window, cx));
        }

        tab = tab.child(div().truncate().child(item.label));
        if let Some(badge_text) = item.badge {
            tab = tab.child(badge(badge_text, BadgeTone::Neutral));
        }
        row = row.child(tab);
    }

    row
}

#[cfg(test)]
mod tests {
    use super::{TabItem, clamp_selection};

    #[test]
    fn clamp_selection_handles_empty_and_overflow() {
        assert_eq!(clamp_selection(3, 0), 0);
        assert_eq!(clamp_selection(3, 2), 1);
        assert_eq!(clamp_selection(1, 2), 1);
    }

    #[test]
    fn tab_item_builders() {
        let item = TabItem::new("终端").badge("3").disabled(true);
        assert_eq!(item.label.as_ref(), "终端");
        assert_eq!(item.badge.as_deref(), Some("3"));
        assert!(item.disabled);
    }
}