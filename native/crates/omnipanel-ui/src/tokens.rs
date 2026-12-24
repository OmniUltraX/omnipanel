//! OmniPanel 设计系统主题令牌。
//!
//! 浅色是默认工作台（对齐官方 `[data-theme="light"]`）；深色对齐官方 `:root`
//! 深色主题。运行时通过 [`set_theme`] / [`set_material`] / [`set_acrylic_intensity`]
//! 切换，既有 `theme::xxx()` 访问器直接读取当前有效调色板，避免组件里散落主题判断。
//!
//! 透明度属于“窗口材质”而不是语义色：Opaque 下所有令牌保持不透明原值；
//! Acrylic 下只降低壳层/画布底色的 alpha，文本、语义色与边框色保持高对比。

use gpui_kit::*;
use std::sync::atomic::{AtomicU8, Ordering};

// ---------------------------------------------------------------------------
// 浅色基准（与改造前完全一致的默认观感）
// ---------------------------------------------------------------------------
pub const BG: u32 = 0xf5f5f7;
pub const BG_DEEPER: u32 = 0xeeeeF2;
pub const SURFACE: u32 = 0xffffff;
pub const SURFACE_HOVER: u32 = 0xf0f0f2;
pub const SURFACE_ACTIVE: u32 = 0xe5e5ea;
pub const FG: u32 = 0x1d1d1f;
pub const FG_2: u32 = 0x3a3a3c;
pub const MUTED: u32 = 0x636366;
pub const META: u32 = 0x8e8e93;
pub const BORDER: u32 = 0xdcdce3;
pub const BORDER_SOFT: u32 = 0xe8e8ed;
pub const ACCENT: u32 = 0x007aff;
pub const ACCENT_HOVER: u32 = 0x0056b3;
pub const ACCENT_ACTIVE: u32 = 0x004085;
pub const SUCCESS: u32 = 0x34c759;
pub const WARN: u32 = 0xff9500;
pub const DANGER: u32 = 0xff3b30;

/// Official light terminal: white paper, dark default text.
pub const TERM_BG: u32 = 0xffffff;
pub const TERM_FG: u32 = 0x1d1d1f;
pub const TERM_CURSOR: u32 = 0x1d1d1f;

// ---------------------------------------------------------------------------
// 深色基准（来自 frontend/src/styles/tokens.css :root）
// ---------------------------------------------------------------------------
pub const DARK_BG: u32 = 0x201d1d;
pub const DARK_BG_DEEPER: u32 = 0x1a1717;
pub const DARK_SURFACE: u32 = 0x302c2c;
pub const DARK_SURFACE_HOVER: u32 = 0x3a3636;
pub const DARK_SURFACE_ACTIVE: u32 = 0x444040;
pub const DARK_SURFACE_ELEVATED: u32 = 0x2b2727;
pub const DARK_FG: u32 = 0xffffff;
pub const DARK_FG_2: u32 = 0xe8e8ed;
pub const DARK_MUTED: u32 = 0xa1a1a6;
pub const DARK_META: u32 = 0x8e8e93;
pub const DARK_BORDER: u32 = 0x464343;
pub const DARK_BORDER_SOFT: u32 = 0x302c2c;
pub const DARK_ACCENT_HOVER: u32 = 0x0056b3;
pub const DARK_ACCENT_ACTIVE: u32 = 0x004085;
pub const DARK_SUCCESS: u32 = 0x30d158;
pub const DARK_WARN: u32 = 0xff9f0a;
pub const DARK_DANGER: u32 = 0xff3b30;
pub const DARK_TERM_BG: u32 = 0x141212;
pub const DARK_TERM_FG: u32 = 0xe8e8ed;
pub const DARK_TERM_CURSOR: u32 = 0xe8e8ed;

/// 尺寸保持紧凑布局（40 / 248 / 30 / 28 / 22），不随主题变化。
pub const FONT_SIZE: f32 = 12.0;
pub const FONT_SIZE_SM: f32 = 12.0;
pub const FONT_SIZE_XS: f32 = 10.5;
pub const FONT_SIZE_TERM: f32 = 12.0;

pub const SIDEBAR_W: f32 = 40.0;
pub const RESOURCE_RAIL_W: f32 = 248.0;
pub const TOPBAR_H: f32 = 30.0;
pub const TABBAR_H: f32 = 30.0;
pub const TOOLBAR_H: f32 = 28.0;
pub const STATUSBAR_H: f32 = 22.0;
/// Inline cards scroll with the stream; this only caps a single card body.
pub const AI_CARD_MAX_H: f32 = 220.0;

pub const SP_1: f32 = 4.0;
pub const SP_2: f32 = 8.0;
pub const SP_3: f32 = 12.0;
pub const SP_6: f32 = 24.0;
pub const RADIUS: f32 = 3.0;

pub const WINDOW_W: f32 = 1280.0;
pub const WINDOW_H: f32 = 800.0;
pub const WINDOW_MIN_W: f32 = 800.0;
pub const WINDOW_MIN_H: f32 = 576.0;

pub const TERM_CELL_W: f32 = 7.225;
pub const TERM_CELL_H: f32 = 17.0;
pub const DIALOG_W: f32 = 400.0;

/// Concrete installed family. GPUI does not resolve the CSS "monospace" alias
/// to a fixed-pitch font on this host; that alias previously painted sans text.
pub const MONO_FONT: &str = "DejaVu Sans Mono";
pub const THINK_BG: u32 = 0xf6f9ff;
pub const THINK_BORDER: u32 = 0xb5cdf2;
pub const APPROVAL_BORDER: u32 = 0x70ad82;
pub const CODE_BG: u32 = 0xf2f3f5;

// ---------------------------------------------------------------------------
// 运行时外观状态
// ---------------------------------------------------------------------------
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ThemeVariant {
    #[default]
    Light,
    Dark,
}

impl ThemeVariant {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Light => "light",
            Self::Dark => "dark",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        match value.trim().to_ascii_lowercase().as_str() {
            "light" | "浅色" => Some(Self::Light),
            "dark" | "深色" => Some(Self::Dark),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum MaterialMode {
    #[default]
    Opaque,
    Acrylic,
}

impl MaterialMode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Opaque => "opaque",
            Self::Acrylic => "acrylic",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        match value.trim().to_ascii_lowercase().as_str() {
            "opaque" | "solid" | "标准" | "不透明" => Some(Self::Opaque),
            "acrylic" | "亚克力" => Some(Self::Acrylic),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum AcrylicIntensity {
    Clear,
    #[default]
    Standard,
    Deep,
}

impl AcrylicIntensity {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Clear => "clear",
            Self::Standard => "standard",
            Self::Deep => "deep",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Clear => "清透",
            Self::Standard => "标准",
            Self::Deep => "沉稳",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        match value.trim().to_ascii_lowercase().as_str() {
            "clear" | "清透" => Some(Self::Clear),
            "standard" | "标准" => Some(Self::Standard),
            "deep" | "沉稳" => Some(Self::Deep),
            _ => None,
        }
    }
}

static THEME_STATE: AtomicU8 = AtomicU8::new(0);
static MATERIAL_STATE: AtomicU8 = AtomicU8::new(0);
static INTENSITY_STATE: AtomicU8 = AtomicU8::new(1);

pub fn theme() -> ThemeVariant {
    match THEME_STATE.load(Ordering::Relaxed) {
        1 => ThemeVariant::Dark,
        _ => ThemeVariant::Light,
    }
}

pub fn set_theme(value: ThemeVariant) {
    THEME_STATE.store(
        match value {
            ThemeVariant::Light => 0,
            ThemeVariant::Dark => 1,
        },
        Ordering::Relaxed,
    );
}

pub fn material() -> MaterialMode {
    match MATERIAL_STATE.load(Ordering::Relaxed) {
        1 => MaterialMode::Acrylic,
        _ => MaterialMode::Opaque,
    }
}

pub fn set_material(value: MaterialMode) {
    MATERIAL_STATE.store(
        match value {
            MaterialMode::Opaque => 0,
            MaterialMode::Acrylic => 1,
        },
        Ordering::Relaxed,
    );
}

pub fn acrylic_intensity() -> AcrylicIntensity {
    match INTENSITY_STATE.load(Ordering::Relaxed) {
        0 => AcrylicIntensity::Clear,
        2 => AcrylicIntensity::Deep,
        _ => AcrylicIntensity::Standard,
    }
}

pub fn set_acrylic_intensity(value: AcrylicIntensity) {
    INTENSITY_STATE.store(
        match value {
            AcrylicIntensity::Clear => 0,
            AcrylicIntensity::Standard => 1,
            AcrylicIntensity::Deep => 2,
        },
        Ordering::Relaxed,
    );
}

pub fn acrylic_active() -> bool {
    material() == MaterialMode::Acrylic
}

// ---------------------------------------------------------------------------
// 调色板
// ---------------------------------------------------------------------------
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Palette {
    pub is_dark: bool,
    pub bg: Rgba,
    pub bg_deeper: Rgba,
    pub surface: Rgba,
    pub surface_hover: Rgba,
    pub surface_active: Rgba,
    pub surface_elevated: Rgba,
    pub fg: Rgba,
    pub fg_2: Rgba,
    pub muted: Rgba,
    pub meta: Rgba,
    pub border: Rgba,
    pub border_soft: Rgba,
    pub accent: Rgba,
    pub accent_hover: Rgba,
    pub accent_active: Rgba,
    pub accent_soft: Rgba,
    pub accent_active_soft: Rgba,
    pub success: Rgba,
    pub success_soft: Rgba,
    pub warn: Rgba,
    pub warn_soft: Rgba,
    pub danger: Rgba,
    pub danger_soft: Rgba,
    pub term_bg: Rgba,
    pub term_fg: Rgba,
    pub term_cursor: Rgba,
    pub term_selection_bg: Rgba,
    pub term_search_bg: Rgba,
    pub code_bg: Rgba,
    pub think_bg: Rgba,
    pub think_border: Rgba,
    pub approval_border: Rgba,
    /// Acrylic 下的窗口根部浅/暗 tint 透明度；Opaque 时为 1.0。
    pub backdrop_alpha: f32,
    /// 主工作区容器在 Acrylic 下透明，让各子层自己叠玻璃。
    pub workspace_clear: bool,
}

impl Palette {
    pub const RADIUS: f32 = RADIUS;
    pub const SPACE: [f32; 4] = [SP_1, SP_2, SP_3, SP_6];
}

/// 纯浅色（不透明）基准调色板。
pub fn light() -> Palette {
    Palette {
        is_dark: false,
        bg: rgb(BG),
        bg_deeper: rgb(BG_DEEPER),
        surface: rgb(SURFACE),
        surface_hover: rgb(SURFACE_HOVER),
        surface_active: rgb(SURFACE_ACTIVE),
        surface_elevated: rgb(SURFACE),
        fg: rgb(FG),
        fg_2: rgb(FG_2),
        muted: rgb(MUTED),
        meta: rgb(META),
        border: rgb(BORDER),
        border_soft: rgb(BORDER_SOFT),
        accent: rgb(ACCENT),
        accent_hover: rgb(ACCENT_HOVER),
        accent_active: rgb(ACCENT_ACTIVE),
        accent_soft: rgb(0xe8f1ff),
        accent_active_soft: rgb(0xcfe3ff),
        success: rgb(SUCCESS),
        success_soft: rgb(0xeaf8ee),
        warn: rgb(WARN),
        warn_soft: rgb(0xfff3df),
        danger: rgb(DANGER),
        danger_soft: rgb(0xffe9e7),
        term_bg: rgb(TERM_BG),
        term_fg: rgb(TERM_FG),
        term_cursor: rgb(TERM_CURSOR),
        term_selection_bg: rgb(0xd7e9ff),
        term_search_bg: rgb(0xffe58a),
        code_bg: rgb(CODE_BG),
        think_bg: rgb(THINK_BG),
        think_border: rgb(THINK_BORDER),
        approval_border: rgb(APPROVAL_BORDER),
        backdrop_alpha: 1.0,
        workspace_clear: false,
    }
}

/// 纯深色（不透明）基准调色板，取自官方 `:root` 深色主题。
pub fn dark() -> Palette {
    Palette {
        is_dark: true,
        bg: rgb(DARK_BG),
        bg_deeper: rgb(DARK_BG_DEEPER),
        surface: rgb(DARK_SURFACE),
        surface_hover: rgb(DARK_SURFACE_HOVER),
        surface_active: rgb(DARK_SURFACE_ACTIVE),
        surface_elevated: rgb(DARK_SURFACE_ELEVATED),
        fg: rgb(DARK_FG),
        fg_2: rgb(DARK_FG_2),
        muted: rgb(DARK_MUTED),
        meta: rgb(DARK_META),
        border: rgb(DARK_BORDER),
        border_soft: rgb(DARK_BORDER_SOFT),
        accent: rgb(ACCENT),
        accent_hover: rgb(DARK_ACCENT_HOVER),
        accent_active: rgb(DARK_ACCENT_ACTIVE),
        accent_soft: rgba(0x007aff29),
        accent_active_soft: rgba(0x007aff4d),
        success: rgb(DARK_SUCCESS),
        success_soft: rgba(0x30d15824),
        warn: rgb(DARK_WARN),
        warn_soft: rgba(0xff9f0a24),
        danger: rgb(DARK_DANGER),
        danger_soft: rgba(0xff3b3024),
        term_bg: rgb(DARK_TERM_BG),
        term_fg: rgb(DARK_TERM_FG),
        term_cursor: rgb(DARK_TERM_CURSOR),
        term_selection_bg: rgb(0x264f78),
        term_search_bg: rgb(0x5c4a12),
        code_bg: rgb(0x262223),
        think_bg: rgb(0x242223),
        think_border: rgb(0x3d4f6a),
        approval_border: rgb(0x4e8f63),
        backdrop_alpha: 1.0,
        workspace_clear: false,
    }
}

#[derive(Clone, Copy)]
struct GlassTuning {
    /// 窗口最底层 tint 的 alpha。
    backdrop: f32,
    /// 标题栏 / 工具栏 / 资源栏 / 导航轨。
    chrome: f32,
    /// 侧栏与状态栏。
    deeper: f32,
    /// 卡片、按钮、输入框表面。
    surface: f32,
    /// 对话框、菜单、命令面板等抬升浮层。
    elevated: f32,
    /// 终端画布底色。
    terminal: f32,
}

fn glass_tuning(intensity: AcrylicIntensity) -> GlassTuning {
    match intensity {
        AcrylicIntensity::Clear => GlassTuning {
            backdrop: 0.70,
            chrome: 0.54,
            deeper: 0.50,
            surface: 0.78,
            elevated: 0.94,
            terminal: 0.62,
        },
        AcrylicIntensity::Standard => GlassTuning {
            backdrop: 0.82,
            chrome: 0.68,
            deeper: 0.64,
            surface: 0.84,
            elevated: 0.97,
            terminal: 0.74,
        },
        AcrylicIntensity::Deep => GlassTuning {
            backdrop: 0.90,
            chrome: 0.78,
            deeper: 0.74,
            surface: 0.92,
            elevated: 0.99,
            terminal: 0.84,
        },
    }
}

fn with_alpha(color: Rgba, alpha: f32) -> Rgba {
    Rgba {
        r: color.r,
        g: color.g,
        b: color.b,
        a: alpha.clamp(0.0, 1.0),
    }
}

/// 纯函数版本：按主题、材质、强度计算有效调色板，便于测试与预览。
pub fn palette_for(
    theme: ThemeVariant,
    material: MaterialMode,
    intensity: AcrylicIntensity,
) -> Palette {
    let mut palette = match theme {
        ThemeVariant::Light => light(),
        ThemeVariant::Dark => dark(),
    };
    if material == MaterialMode::Acrylic {
        let tuning = glass_tuning(intensity);
        palette.backdrop_alpha = tuning.backdrop;
        palette.bg = with_alpha(palette.bg, tuning.chrome);
        palette.bg_deeper = with_alpha(palette.bg_deeper, tuning.deeper);
        palette.surface = with_alpha(palette.surface, tuning.surface);
        palette.surface_hover = with_alpha(palette.surface_hover, tuning.surface);
        palette.surface_active = with_alpha(palette.surface_active, tuning.surface);
        palette.surface_elevated = with_alpha(palette.surface_elevated, tuning.elevated);
        palette.term_bg = with_alpha(palette.term_bg, tuning.terminal);
        palette.border = with_alpha(palette.border, 0.88);
        palette.border_soft = with_alpha(palette.border_soft, 0.78);
        palette.workspace_clear = true;
    }
    palette
}

/// 当前生效调色板。
pub fn palette() -> Palette {
    palette_for(theme(), material(), acrylic_intensity())
}

// ---------------------------------------------------------------------------
// 兼容旧代码的访问器：全部读取当前生效调色板
// ---------------------------------------------------------------------------
pub fn bg() -> Rgba {
    palette().bg
}
pub fn bg_deeper() -> Rgba {
    palette().bg_deeper
}
pub fn surface() -> Rgba {
    palette().surface
}
pub fn surface_hover() -> Rgba {
    palette().surface_hover
}
pub fn surface_active() -> Rgba {
    palette().surface_active
}
pub fn surface_elevated() -> Rgba {
    palette().surface_elevated
}
pub fn fg() -> Rgba {
    palette().fg
}
pub fn fg_2() -> Rgba {
    palette().fg_2
}
pub fn muted() -> Rgba {
    palette().muted
}
pub fn meta() -> Rgba {
    palette().meta
}
pub fn border() -> Rgba {
    palette().border
}
pub fn border_soft() -> Rgba {
    palette().border_soft
}
pub fn accent() -> Rgba {
    palette().accent
}
pub fn accent_hover() -> Rgba {
    palette().accent_hover
}
pub fn accent_active() -> Rgba {
    palette().accent_active
}
pub fn accent_soft() -> Rgba {
    palette().accent_soft
}
pub fn accent_active_soft() -> Rgba {
    palette().accent_active_soft
}
pub fn success() -> Rgba {
    palette().success
}
pub fn success_soft() -> Rgba {
    palette().success_soft
}
pub fn warn() -> Rgba {
    palette().warn
}
pub fn warn_soft() -> Rgba {
    palette().warn_soft
}
pub fn danger() -> Rgba {
    palette().danger
}
pub fn danger_soft() -> Rgba {
    palette().danger_soft
}
pub fn term_bg() -> Rgba {
    palette().term_bg
}
/// 终端画布内层背景：Acrylic 下透明，避免 viewport / TerminalView / pane 重复叠 alpha
/// 把玻璃压成不透明；Opaque 下保持与原实现一致的不透明终端底。
pub fn term_surface_inner() -> Rgba {
    if acrylic_active() {
        rgba(0x00000000)
    } else {
        palette().term_bg
    }
}
pub fn term_fg() -> Rgba {
    palette().term_fg
}
pub fn term_cursor() -> Rgba {
    palette().term_cursor
}
pub fn term_selection_bg() -> Rgba {
    palette().term_selection_bg
}
pub fn term_search_bg() -> Rgba {
    palette().term_search_bg
}
pub fn code_bg() -> Rgba {
    palette().code_bg
}
pub fn think_bg() -> Rgba {
    palette().think_bg
}
pub fn think_border() -> Rgba {
    palette().think_border
}
pub fn approval_border() -> Rgba {
    palette().approval_border
}

/// 窗口最底层：Opaque 为不透明底色；Acrylic 为低 alpha 冷调/暖调 tint。
pub fn window_backdrop() -> Rgba {
    let p = palette();
    if !acrylic_active() {
        return p.bg;
    }
    if p.is_dark {
        rgba_with_alpha(0x181616, p.backdrop_alpha)
    } else {
        rgba_with_alpha(0xf6f6f9, p.backdrop_alpha)
    }
}

/// 主工作区父容器：Acrylic 下保持透明，由工具条/终端画布/表格各自叠层，
/// 避免两层高 alpha 白底叠加后把亚克力压成不透明。
pub fn workspace_bg() -> Rgba {
    let p = palette();
    if p.workspace_clear {
        rgba(0x00000000)
    } else {
        p.surface
    }
}

/// 浮层遮罩。
pub fn scrim() -> Hsla {
    if palette().is_dark {
        hsla(0.0, 0.0, 0.0, 0.58)
    } else {
        hsla(0.0, 0.0, 0.0, 0.42)
    }
}

fn rgba_with_alpha(rgb_hex: u32, alpha: f32) -> Rgba {
    let mut c = rgb(rgb_hex);
    c.a = alpha.clamp(0.0, 1.0);
    c
}

#[cfg(test)]
mod tests {
    // 注意：不要 `use super::*`——父模块 glob 引入的 gpui_kit 会带入同名
    // `test` 属性宏，遮蔽内置 `#[test]` 导致递归展开。
    use super::{
        AcrylicIntensity, MaterialMode, Palette, ThemeVariant, accent, bg, border, dark, light,
        palette_for, term_fg,
    };

    #[test]
    fn light_palette_matches_legacy_accessors() {
        let p = light();
        assert_eq!(p.bg, bg());
        assert_eq!(p.accent, accent());
        assert_eq!(p.border, border());
        assert_eq!(p.term_fg, term_fg());
        assert_eq!(Palette::RADIUS, 3.0);
        assert_eq!(Palette::SPACE, [4.0, 8.0, 12.0, 24.0]);
    }

    #[test]
    fn dark_palette_uses_official_dark_tokens() {
        let d = dark();
        assert!(d.is_dark);
        assert_eq!(d.fg, gpui_kit::rgb(0xffffff));
        assert_eq!(d.term_bg, gpui_kit::rgb(0x141212));
        assert_eq!(d.accent, gpui_kit::rgb(0x007aff));
    }

    #[test]
    fn acrylic_lowers_surface_alpha_and_intensity_orders_opacity() {
        let clear = palette_for(
            ThemeVariant::Light,
            MaterialMode::Acrylic,
            AcrylicIntensity::Clear,
        );
        let standard = palette_for(
            ThemeVariant::Light,
            MaterialMode::Acrylic,
            AcrylicIntensity::Standard,
        );
        let deep = palette_for(
            ThemeVariant::Light,
            MaterialMode::Acrylic,
            AcrylicIntensity::Deep,
        );
        assert!(clear.term_bg.a < standard.term_bg.a);
        assert!(standard.term_bg.a < deep.term_bg.a);
        assert!(standard.term_bg.a < 1.0);
        assert!(standard.workspace_clear);
        assert!(!light().workspace_clear);
    }

    #[test]
    fn opaque_preserves_existing_light_colors() {
        let p = palette_for(
            ThemeVariant::Light,
            MaterialMode::Opaque,
            AcrylicIntensity::Standard,
        );
        assert_eq!(p.bg, gpui_kit::rgb(0xf5f5f7));
        assert_eq!(p.term_bg, gpui_kit::rgb(0xffffff));
        assert_eq!(p.bg.a, 1.0);
    }
}