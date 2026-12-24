//! One measured typography used by PTY glyphs, cursor, selection and viewport.
use gpui_kit::*;
use omnipanel_app_core::terminal_settings::TerminalSettings;
#[derive(Clone, Debug, PartialEq)]
pub struct TerminalTypography {
    pub family: SharedString,
    pub size: f32,
    pub cell_width: f32,
    pub cell_height: f32,
}
impl TerminalTypography {
    pub fn resolve(settings: &TerminalSettings, cx: &App, strict: bool) -> Result<Self, String> {
        settings.validate()?;
        let names = cx.text_system().all_font_names();
        let requested = names
            .iter()
            .find(|name| name.eq_ignore_ascii_case(settings.font_family.trim()))
            .cloned();
        if strict && requested.is_none() {
            return Err(
                "字体未安装/不可识别；请使用本页列出的已安装等宽字体，不会安装系统字体".into(),
            );
        }
        let family = requested
            .or_else(|| {
                // Linux-accepted defaults first; then fonts commonly present on Windows.
                // Startup resolve is non-strict, so a missing DejaVu must not crash the shell.
                [
                    "DejaVu Sans Mono",
                    "Liberation Mono",
                    "Cascadia Mono",
                    "Cascadia Code",
                    "Consolas",
                    "Courier New",
                ]
                .iter()
                .find_map(|n| {
                    names
                        .iter()
                        .find(|v| v.eq_ignore_ascii_case(n))
                        .cloned()
                })
            })
            .unwrap_or_else(|| omnipanel_ui::tokens::MONO_FONT.into());
        let id = cx.text_system().resolve_font(&font(family.clone()));
        let width = |c| {
            cx.text_system()
                .advance(id, px(settings.font_size), c)
                .map(|s| s.width / px(1.))
                .map_err(|e| format!("字体测量失败：{e}"))
        };
        let w = width('M')?;
        if !w.is_finite() || w <= 0. {
            return Err("字体字形宽度无效".into());
        }
        if strict && (width('i')? - w).abs() > 0.05 || strict && (width('W')? - w).abs() > 0.05 {
            return Err("字体不是等宽字体，拒绝保存以避免字形/选区/PTY列漂移".into());
        }
        Ok(Self {
            family: family.into(),
            size: settings.font_size,
            cell_width: w,
            cell_height: settings.font_size * settings.line_height,
        })
    }
}
