use gpui_kit::prelude::*;
use gpui_kit::*;

use crate::icons::{self, NavIcon};
use crate::tokens as theme;

pub fn nav_button(
    id: &'static str,
    icon: NavIcon,
    _label: &'static str,
    active: bool,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    let color = if active {
        theme::accent()
    } else {
        theme::muted()
    };
    div()
        .id(id)
        .w(px(32.))
        .h(px(30.))
        .rounded(px(theme::RADIUS))
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .gap(px(1.))
        .relative()
        .cursor_pointer()
        .hover(|d| d.bg(theme::surface_hover()))
        .when(active, |d| {
            d.bg(theme::accent_soft()).child(
                div()
                    .absolute()
                    .left(px(1.))
                    .top(px(6.))
                    .bottom(px(6.))
                    .w(px(2.))
                    .rounded(px(1.))
                    .bg(theme::accent()),
            )
        })
        .on_click(on_click)
        .child(icons::nav_icon(icon, 18.0, color))
}

pub fn rail_item(
    id: impl Into<SharedString>,
    title: impl Into<SharedString>,
    meta: impl Into<SharedString>,
    selected: bool,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    let title: SharedString = title.into();
    let meta: SharedString = meta.into();
    let id: SharedString = id.into();
    div()
        .id(ElementId::Name(format!("rail-{id}").into()))
        .w_full()
        .px(px(theme::SP_2))
        .py(px(theme::SP_2))
        .rounded(px(theme::RADIUS))
        .cursor_pointer()
        .hover(|d| d.bg(theme::surface_hover()))
        .when(selected, |d| d.bg(theme::surface()))
        .on_click(on_click)
        .child(
            div()
                .text_size(px(theme::FONT_SIZE_SM))
                .text_color(if selected { theme::fg() } else { theme::fg_2() })
                .child(title),
        )
        .child(
            div()
                .text_size(px(theme::FONT_SIZE_XS))
                .text_color(theme::meta())
                .child(meta),
        )
}

pub fn topbar(
    title: impl Into<SharedString>,
    trailing: impl Into<SharedString>,
) -> impl IntoElement {
    div()
        .h(px(theme::TOPBAR_H))
        .flex_shrink_0()
        .flex()
        .flex_row()
        .items_center()
        .px(px(theme::SP_3))
        .bg(theme::bg())
        .border_b_1()
        .border_color(theme::border())
        .child(
            div()
                .text_size(px(theme::FONT_SIZE))
                .text_color(theme::fg())
                .child(title.into()),
        )
        .child(div().flex_1())
        .child(
            div()
                .text_size(px(theme::FONT_SIZE_XS))
                .text_color(theme::meta())
                .child(trailing.into()),
        )
}

pub fn tab_bar_row() -> Div {
    div()
        .h(px(theme::TABBAR_H))
        .flex_shrink_0()
        .flex()
        .flex_row()
        .items_center()
        .px(px(theme::SP_1))
        .gap(px(2.))
        .bg(rgba(0x00000000))
        .border_b_1()
        .border_color(theme::border())
}

pub fn status_bar(
    left: impl Into<SharedString>,
    right: impl Into<SharedString>,
    error: SharedString,
) -> impl IntoElement {
    div()
        .h(px(theme::STATUSBAR_H))
        .w_full()
        .flex_shrink_0()
        .overflow_hidden()
        .flex()
        .flex_row()
        .items_center()
        .px(px(theme::SP_2))
        .gap(px(theme::SP_2))
        .bg(theme::bg_deeper())
        .border_t_1()
        .border_color(theme::border())
        .text_size(px(theme::FONT_SIZE_XS))
        .text_color(theme::meta())
        .child(div().flex_1().min_w_0().truncate().child(left.into()))
        .when(!error.is_empty(), |d| {
            d.child(div().text_color(theme::danger()).child(error))
        })
        .child(div().flex_shrink_0().child(right.into()))
}

/// Single, honest identity for the experimental fixture shell.
/// Shown once on the status bar; do not repeat this manifesto in the topbar,
/// toolbar, or every AI card.
pub fn fixture_identity() -> &'static str {
    "实验版 · SSH 测试服务"
}

pub fn dim_scrim() -> Hsla {
    theme::scrim()
}

pub fn field_block(label: &'static str, child: impl IntoElement) -> impl IntoElement {
    div()
        .debug_selector(move || format!("field-{label}"))
        .flex()
        .flex_col()
        .gap(px(theme::SP_1))
        .child(
            div()
                .text_size(px(theme::FONT_SIZE_SM))
                .text_color(theme::muted())
                .child(label),
        )
        .child(child)
}

pub fn fixture_badge(text: impl Into<SharedString>) -> impl IntoElement {
    div()
        .px(px(theme::SP_2))
        .py(px(2.))
        .rounded(px(theme::RADIUS))
        .border_1()
        .border_color(theme::border())
        .text_size(px(theme::FONT_SIZE_XS))
        .text_color(theme::meta())
        .child(text.into())
}

pub fn session_tree_item(
    id: impl Into<SharedString>,
    title: impl Into<SharedString>,
    meta: impl Into<SharedString>,
    selected: bool,
    connected: bool,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    let title: SharedString = title.into();
    let meta: SharedString = meta.into();
    let id: SharedString = id.into();
    div()
        .id(ElementId::Name(format!("session-{id}").into()))
        .debug_selector(move || format!("session-{id}"))
        .w_full()
        .h(px(23.))
        .flex_shrink_0()
        .overflow_hidden()
        .pl(px(22.))
        .pr(px(6.))
        .py(px(3.))
        .rounded(px(0.))
        .cursor_pointer()
        .hover(|d| d.bg(theme::surface_hover()))
        .when(selected, |d| d.bg(theme::accent_soft()))
        .on_click(on_click)
        .child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap(px(theme::SP_1))
                .child(div().w(px(7.)).h(px(7.)).rounded(px(4.)).bg(if connected {
                    theme::success()
                } else {
                    theme::meta()
                }))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .text_size(px(theme::FONT_SIZE_SM))
                        .text_color(if selected { theme::fg() } else { theme::fg_2() })
                        .child(title),
                )
                .child(
                    div()
                        .text_size(px(theme::FONT_SIZE_XS))
                        .text_color(theme::meta())
                        .child(meta),
                ),
        )
}

pub fn toolbar_chip(text: impl Into<SharedString>, emphasis: bool) -> impl IntoElement {
    div()
        .px(px(theme::SP_2))
        .py(px(1.))
        .rounded(px(theme::RADIUS))
        .bg(if emphasis {
            theme::accent()
        } else {
            theme::success_soft()
        })
        .text_size(px(theme::FONT_SIZE_XS))
        .text_color(if emphasis {
            rgb(0xffffff)
        } else {
            theme::fg_2()
        })
        .child(text.into())
}
