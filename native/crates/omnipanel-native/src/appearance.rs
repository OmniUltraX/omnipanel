//! 外观设置（主题 / 窗口材质 / 亚克力强度）的加载、持久化与运行时应用。

use std::path::Path;

use gpui_kit::component::{Theme, ThemeMode};
use gpui_kit::{App, px, rgb};
use omnipanel_app_core::serde_json::{self, json};
use omnipanel_ui::tokens::{
    self, AcrylicIntensity, MaterialMode, ThemeVariant,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AppearanceSettings {
    pub theme: ThemeVariant,
    pub material: MaterialMode,
    pub intensity: AcrylicIntensity,
}

impl Default for AppearanceSettings {
    fn default() -> Self {
        Self {
            theme: ThemeVariant::Light,
            material: MaterialMode::Acrylic,
            intensity: AcrylicIntensity::Standard,
        }
    }
}

fn settings_path(root: &Path) -> std::path::PathBuf {
    root.join("appearance.json")
}

/// 读取外观设置；环境变量用于验收/自动化覆盖（不写回配置文件）。
pub fn load(root: &Path) -> AppearanceSettings {
    let mut settings = AppearanceSettings::default();
    if let Ok(text) = std::fs::read_to_string(settings_path(root)) {
        if let Ok(value) = serde_json::from_str::<serde_json::Value>(&text) {
            if let Some(v) = value.get("theme").and_then(|v| v.as_str()) {
                if let Some(theme) = ThemeVariant::parse(v) {
                    settings.theme = theme;
                }
            }
            if let Some(v) = value.get("material").and_then(|v| v.as_str()) {
                if let Some(material) = MaterialMode::parse(v) {
                    settings.material = material;
                }
            }
            if let Some(v) = value.get("intensity").and_then(|v| v.as_str()) {
                if let Some(intensity) = AcrylicIntensity::parse(v) {
                    settings.intensity = intensity;
                }
            }
        }
    }
    if let Some(v) = std::env::var_os("OMNIPANEL_NATIVE_THEME") {
        if let Some(theme) = ThemeVariant::parse(&v.to_string_lossy()) {
            settings.theme = theme;
        }
    }
    if let Some(v) = std::env::var_os("OMNIPANEL_NATIVE_MATERIAL") {
        if let Some(material) = MaterialMode::parse(&v.to_string_lossy()) {
            settings.material = material;
        }
    }
    if let Some(v) = std::env::var_os("OMNIPANEL_NATIVE_ACRYLIC") {
        if let Some(intensity) = AcrylicIntensity::parse(&v.to_string_lossy()) {
            settings.intensity = intensity;
        }
    }
    settings
}

pub fn save(root: &Path, settings: AppearanceSettings) -> Result<(), String> {
    let path = settings_path(root);
    let payload = json!({
        "theme": settings.theme.as_str(),
        "material": settings.material.as_str(),
        "intensity": settings.intensity.as_str(),
    });
    let bytes = serde_json::to_vec_pretty(&payload).map_err(|e| e.to_string())?;
    std::fs::write(&path, bytes).map_err(|e| format!("{}: {e}", path.display()))
}

/// 应用设置到运行时令牌与 gpui-component 主题，供启动和设置页即时切换复用。
pub fn apply_runtime(settings: AppearanceSettings, cx: &mut App) {
    tokens::set_theme(settings.theme);
    tokens::set_acrylic_intensity(settings.intensity);
    tokens::set_material(settings.material);
    crate::window_material::invalidate();
    let mode = match settings.theme {
        ThemeVariant::Light => ThemeMode::Light,
        ThemeVariant::Dark => ThemeMode::Dark,
    };
    Theme::change(mode, None, cx);
    sync_component_theme(cx);
    crate::terminal_toolbar::apply_menu_focus_theme(cx);
}

/// 将自绘令牌同步给 gpui-component 内置控件（Button / Input / Menu / Table 等）。
pub fn sync_component_theme(cx: &mut App) {
    Theme::update(cx, |t| {
        t.font_size = px(tokens::FONT_SIZE);
        t.mono_font_size = px(tokens::FONT_SIZE_TERM);
        t.mono_font_family = tokens::MONO_FONT.into();
        t.radius = px(tokens::RADIUS);
        t.radius_lg = px(tokens::RADIUS);
        t.shadow = true;

        t.colors.background = tokens::bg().into();
        t.colors.foreground = tokens::fg().into();
        t.colors.border = tokens::border().into();
        t.colors.input = tokens::surface().into();
        t.colors.ring = tokens::accent().into();
        t.colors.muted = tokens::surface().into();
        t.colors.muted_foreground = tokens::muted().into();
        t.colors.secondary = tokens::surface().into();
        t.colors.secondary_hover = tokens::surface_hover().into();
        t.colors.secondary_active = tokens::surface_active().into();
        t.colors.secondary_foreground = tokens::fg_2().into();
        t.colors.popover = tokens::surface_elevated().into();
        t.colors.popover_foreground = tokens::fg().into();
        t.colors.accent = tokens::accent_soft().into();
        t.colors.accent_foreground = tokens::fg().into();
        t.colors.primary = tokens::accent().into();
        t.colors.primary_foreground = rgb(0xffffff).into();
        t.colors.primary_hover = tokens::accent_hover().into();
        t.colors.primary_active = tokens::accent_active().into();
        t.colors.button = tokens::surface().into();
        t.colors.button_hover = tokens::surface_hover().into();
        t.colors.button_active = tokens::surface_active().into();
        t.colors.button_foreground = tokens::fg().into();
        t.colors.button_primary = tokens::accent().into();
        t.colors.button_primary_hover = tokens::accent_hover().into();
        t.colors.button_primary_active = tokens::accent_active().into();
        t.colors.button_primary_foreground = rgb(0xffffff).into();
        t.colors.list = tokens::surface().into();
        t.colors.list_hover = tokens::surface_hover().into();
        t.colors.list_active = tokens::accent_soft().into();
        t.colors.table = tokens::surface().into();
        t.colors.table_head = tokens::bg().into();
        t.colors.table_head_foreground = tokens::muted().into();
        t.colors.table_hover = tokens::surface_hover().into();
        t.colors.table_active = tokens::accent_soft().into();
        t.colors.table_even = tokens::bg().into();
        t.colors.table_row_border = tokens::border_soft().into();
        t.colors.tab_bar = tokens::bg().into();
        t.colors.tab = tokens::bg().into();
        t.colors.tab_active = tokens::surface().into();
        t.colors.tab_foreground = tokens::muted().into();
        t.colors.tab_active_foreground = tokens::fg().into();
        t.colors.title_bar = tokens::bg().into();
        t.colors.title_bar_border = tokens::border().into();
        t.colors.status_bar = tokens::bg_deeper().into();
        t.colors.status_bar_border = tokens::border().into();
        t.colors.sidebar = tokens::bg_deeper().into();
        t.colors.sidebar_border = tokens::border().into();
        t.colors.sidebar_foreground = tokens::fg_2().into();
        t.colors.sidebar_accent = tokens::accent_soft().into();
        t.colors.selection = tokens::accent_active_soft().into();
        t.colors.overlay = tokens::scrim().into();
        t.colors.danger = tokens::danger().into();
        t.colors.danger_foreground = rgb(0xffffff).into();
        t.colors.success = tokens::success().into();
        t.colors.success_foreground = rgb(0x0b2a12).into();
        t.colors.warning = tokens::warn().into();
        t.colors.warning_foreground = rgb(0x2a1c00).into();
        t.colors.scrollbar = tokens::border_soft().into();
        t.colors.scrollbar_thumb = tokens::border().into();
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_appearance_keeps_light_and_enables_acrylic() {
        let d = AppearanceSettings::default();
        assert_eq!(d.theme, ThemeVariant::Light);
        assert_eq!(d.material, MaterialMode::Acrylic);
        assert_eq!(d.intensity, AcrylicIntensity::Standard);
    }
}