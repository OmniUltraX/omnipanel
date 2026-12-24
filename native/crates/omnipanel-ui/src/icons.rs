//! Official OmniPanel nav icons (24×24, stroke 1.8) plus the 32px product mark.
//! Sources and license: `assets/LICENSE-ASSETS.txt`.

use std::sync::Arc;

use gpui_kit::*;

use crate::tokens as theme;

const TERMINAL_SVG: &[u8] = include_bytes!("../assets/icons/terminal.svg");
const DATABASE_SVG: &[u8] = include_bytes!("../assets/icons/database.svg");
const APP_ICON: &[u8] = include_bytes!("../assets/icon-32.png");

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum NavIcon {
    Terminal,
    Database,
}

pub fn nav_icon(kind: NavIcon, size: f32, color: Rgba) -> impl IntoElement {
    let data = match kind {
        NavIcon::Terminal => TERMINAL_SVG,
        NavIcon::Database => DATABASE_SVG,
    };
    svg()
        .data(data)
        .size(px(size))
        .text_color(color)
        .flex_shrink_0()
}

pub fn app_mark(size: f32) -> impl IntoElement {
    let image = Arc::new(Image::from_bytes(ImageFormat::Png, APP_ICON.to_vec()));
    img(ImageSource::Image(image))
        .size(px(size))
        .flex_shrink_0()
        .rounded(px(theme::RADIUS))
}
