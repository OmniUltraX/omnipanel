//! 设计系统 v1 基础控件：Badge / SectionLabel / Kbd / Divider。
//!
//! 颜色全部来自 [`crate::tokens`] 的语义令牌，不直接写死十六进制色值
//! （tokens 本身除外）。

use gpui_kit::*;

use crate::tokens;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BadgeTone {
    Neutral,
    Accent,
    Success,
    Warn,
    Danger,
}

impl BadgeTone {
    /// 返回 `(背景色, 前景色)`。
    pub fn colors(self) -> (Rgba, Rgba) {
        match self {
            Self::Neutral => (tokens::surface_active(), tokens::fg_2()),
            Self::Accent => (tokens::accent_soft(), tokens::accent()),
            Self::Success => (tokens::success_soft(), tokens::success()),
            Self::Warn => (tokens::warn_soft(), tokens::warn()),
            Self::Danger => (tokens::danger_soft(), tokens::danger()),
        }
    }
}

/// 小型状态徽标（沿用工具栏 chip 的圆角/字号令牌）。
pub fn badge(text: impl Into<SharedString>, tone: BadgeTone) -> impl IntoElement {
    let (background, foreground) = tone.colors();
    div()
        .px(px(tokens::SP_2))
        .py(px(1.))
        .rounded(px(tokens::RADIUS))
        .bg(background)
        .text_size(px(tokens::FONT_SIZE_XS))
        .text_color(foreground)
        .child(text.into())
}

/// 分组标题（侧栏/设置页的一级小标题）。
pub fn section_label(text: impl Into<SharedString>) -> impl IntoElement {
    div()
        .px(px(tokens::SP_2))
        .py(px(tokens::SP_1))
        .text_size(px(tokens::FONT_SIZE_XS))
        .text_color(tokens::meta())
        .child(text.into())
}

/// 等宽键帽，用于快捷键提示。
pub fn kbd(text: impl Into<SharedString>) -> impl IntoElement {
    div()
        .px(px(tokens::SP_1))
        .py(px(1.))
        .rounded(px(tokens::RADIUS))
        .border_1()
        .border_color(tokens::border())
        .bg(tokens::surface())
        .font_family(tokens::MONO_FONT)
        .text_size(px(tokens::FONT_SIZE_XS))
        .text_color(tokens::muted())
        .child(text.into())
}

/// 1px 语义分隔线。
pub fn divider() -> impl IntoElement {
    div()
        .w_full()
        .h(px(1.))
        .bg(tokens::border())
        .flex_shrink_0()
}

#[cfg(test)]
mod tests {
    // 显式导入，避免 `use super::*` 把 gpui_kit 的 `test` 属性宏带进测试模块。
    use super::BadgeTone;
    use crate::tokens;

    #[test]
    fn badge_tones_use_semantic_tokens() {
        assert_eq!(
            BadgeTone::Accent.colors(),
            (tokens::accent_soft(), tokens::accent())
        );
        assert_eq!(
            BadgeTone::Danger.colors(),
            (tokens::danger_soft(), tokens::danger())
        );
        let (bg, fg) = BadgeTone::Neutral.colors();
        assert_eq!(fg, tokens::fg_2());
        assert_ne!(bg, fg);
    }
}