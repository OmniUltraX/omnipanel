use gpui_kit::prelude::*;
use gpui_kit::*;

use crate::tokens as theme;

pub fn empty_state(
    title: impl Into<SharedString>,
    body: impl Into<SharedString>,
) -> impl IntoElement {
    div()
        .flex_1()
        .min_h_0()
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .gap(px(theme::SP_2))
        .px(px(theme::SP_6))
        .child(div().text_color(theme::fg()).child(title.into()))
        .child(
            div()
                .text_size(px(theme::FONT_SIZE_SM))
                .text_color(theme::muted())
                .child(body.into()),
        )
}

pub fn error_banner(text: impl Into<SharedString>) -> impl IntoElement {
    div()
        .px(px(theme::SP_3))
        .py(px(theme::SP_1))
        .text_size(px(theme::FONT_SIZE_SM))
        .text_color(theme::danger())
        .child(text.into())
}

pub fn loading_line(text: impl Into<SharedString>) -> impl IntoElement {
    div()
        .px(px(theme::SP_3))
        .py(px(theme::SP_1))
        .text_size(px(theme::FONT_SIZE_SM))
        .text_color(theme::muted())
        .child(text.into())
}
