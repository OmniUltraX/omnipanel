//! 外观相关窗口桥接：窗口材质能力探测与应用（Mica / Mica Alt / Acrylic / Blur）。
//!
//! 配置事实源在前端 settingsStore；本模块仅提供系统能力与窗口句柄操作，
//! 失败时返回降级结果而非抛错，避免前端出现透明但无效果导致内容不可读。

use omnipanel_error::OmniError;
use serde::Serialize;
use specta::Type;
use tauri::{AppHandle, Manager};

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct WindowMaterialCapabilities {
    /// "windows" | "macos" | "linux"
    pub os: String,
    /// Windows build number（如 22631）
    pub build: Option<u32>,
    /// ["none", "mica", "mica-alt", "acrylic", "blur"] 的子集
    pub supported: Vec<String>,
    pub notes: Option<String>,
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct AppliedWindowMaterial {
    pub applied: String,
    pub fallback_reason: Option<String>,
}

fn normalize_material(material: &str) -> String {
    match material.trim().to_ascii_lowercase().as_str() {
        "mica" => "mica",
        "mica-alt" | "mica_alt" | "tabbed" => "mica-alt",
        "acrylic" => "acrylic",
        "blur" => "blur",
        _ => "none",
    }
    .to_string()
}

fn supported_list(items: &[&str]) -> Vec<String> {
    items.iter().map(|s| (*s).to_string()).collect()
}

fn capabilities_for(platform: &str, build: Option<u32>) -> WindowMaterialCapabilities {
    match platform {
        "windows" => {
            let build = build.unwrap_or(0);
            if build >= 22621 {
                WindowMaterialCapabilities {
                    os: "windows".into(),
                    build: Some(build),
                    supported: supported_list(&["none", "mica", "mica-alt", "acrylic", "blur"]),
                    notes: None,
                }
            } else if build >= 22000 {
                WindowMaterialCapabilities {
                    os: "windows".into(),
                    build: Some(build),
                    supported: supported_list(&["none", "mica", "acrylic", "blur"]),
                    notes: Some(
                        "Windows 11 21H2 的云母为实验特性，推荐 Windows 11 22H2 及以上或使用模糊。"
                            .into(),
                    ),
                }
            } else if build >= 17763 {
                WindowMaterialCapabilities {
                    os: "windows".into(),
                    build: Some(build),
                    supported: supported_list(&["none", "acrylic", "blur"]),
                    notes: Some(
                        "Windows 10 的亚克力在拖动/缩放窗口时可能卡顿，推荐使用模糊或升级 Windows 11。"
                            .into(),
                    ),
                }
            } else {
                WindowMaterialCapabilities {
                    os: "windows".into(),
                    build: Some(build),
                    supported: supported_list(&["none"]),
                    notes: Some("当前 Windows 版本不支持窗口材质。".into()),
                }
            }
        }
        "macos" => WindowMaterialCapabilities {
            os: "macos".into(),
            build: None,
            supported: supported_list(&["none", "mica", "mica-alt", "acrylic", "blur"]),
            notes: Some("macOS 使用系统 Vibrancy 材质（映射为等价视觉效果）。".into()),
        },
        _ => WindowMaterialCapabilities {
            os: platform.into(),
            build: None,
            supported: supported_list(&["none"]),
            notes: Some("当前平台暂不支持原生窗口材质。".into()),
        },
    }
}

#[cfg(windows)]
fn windows_build_number() -> Option<u32> {
    use winreg::enums::HKEY_LOCAL_MACHINE;
    use winreg::RegKey;
    let hklm = RegKey::predef(HKEY_LOCAL_MACHINE);
    let key = hklm
        .open_subkey("SOFTWARE\\Microsoft\\Windows NT\\CurrentVersion")
        .ok()?;
    let build: String = key.get_value("CurrentBuildNumber").ok()?;
    build.trim().parse().ok()
}

fn detect_capabilities() -> WindowMaterialCapabilities {
    #[cfg(windows)]
    {
        capabilities_for("windows", windows_build_number())
    }
    #[cfg(target_os = "macos")]
    {
        capabilities_for("macos", None)
    }
    #[cfg(not(any(windows, target_os = "macos")))]
    {
        capabilities_for("linux", None)
    }
}

/// 只对应用自己的主窗 / 工作区窗 / 模块窗应用材质；跳过 splash、quick launcher。
fn is_target_window(label: &str) -> bool {
    label == "main" || label.starts_with("workspace-") || label.starts_with("module-")
}

#[cfg(windows)]
fn clear_window_effects(window: &tauri::WebviewWindow) {
    use window_vibrancy::*;
    let _ = clear_blur(window);
    let _ = clear_acrylic(window);
    let _ = clear_mica(window);
    let _ = clear_tabbed(window);
}

#[cfg(windows)]
fn apply_window_effect(
    window: &tauri::WebviewWindow,
    material: &str,
    dark: bool,
) -> Result<(), String> {
    use window_vibrancy::*;
    clear_window_effects(window);
    let tint: Option<Color> = if dark {
        Some((32, 29, 29, 160))
    } else {
        Some((245, 245, 247, 160))
    };
    let result = match material {
        "mica" => apply_mica(window, Some(dark)),
        "mica-alt" => apply_tabbed(window, Some(dark)),
        "acrylic" => apply_acrylic(window, tint),
        "blur" => apply_blur(window, tint),
        _ => Ok(()),
    };
    result.map_err(|e| format!("应用窗口材质失败: {e}"))
}

#[cfg(target_os = "macos")]
fn clear_window_effects(window: &tauri::WebviewWindow) {
    use window_vibrancy::*;
    let _ = clear_vibrancy(window);
}

#[cfg(target_os = "macos")]
fn apply_window_effect(
    window: &tauri::WebviewWindow,
    material: &str,
    _dark: bool,
) -> Result<(), String> {
    use window_vibrancy::*;
    let _ = clear_vibrancy(window);
    let mat = match material {
        "mica" => NSVisualEffectMaterial::UnderWindowBackground,
        "mica-alt" => NSVisualEffectMaterial::Sidebar,
        "acrylic" => NSVisualEffectMaterial::HudWindow,
        "blur" => NSVisualEffectMaterial::UnderWindowBackground,
        _ => return Ok(()),
    };
    apply_vibrancy(window, mat, Some(NSVisualEffectState::Active), None)
        .map_err(|e| format!("应用窗口材质失败: {e}"))
}

#[cfg(not(any(windows, target_os = "macos")))]
fn clear_window_effects(_window: &tauri::WebviewWindow) {}

#[cfg(not(any(windows, target_os = "macos")))]
fn apply_window_effect(
    _window: &tauri::WebviewWindow,
    _material: &str,
    _dark: bool,
) -> Result<(), String> {
    Ok(())
}

fn apply_to_windows(app: &AppHandle, material: &str, dark: bool) -> Result<(), String> {
    let windows = app.webview_windows();
    let mut first_error: Option<String> = None;
    for (label, window) in windows {
        if !is_target_window(&label) {
            continue;
        }
        let _ = window.set_theme(Some(if dark {
            tauri::Theme::Dark
        } else {
            tauri::Theme::Light
        }));
        if let Err(e) = apply_window_effect(&window, material, dark) {
            if first_error.is_none() {
                first_error = Some(e);
            }
        }
    }
    match first_error {
        Some(e) => Err(e),
        None => Ok(()),
    }
}

/// 查询当前系统支持的窗口材质。
#[tauri::command]
#[specta::specta]
pub async fn appearance_window_capabilities() -> Result<WindowMaterialCapabilities, OmniError> {
    Ok(detect_capabilities())
}

/// 对所有应用窗口应用（或清除）指定窗口材质，并同步原生窗口明暗主题。
#[tauri::command]
#[specta::specta]
pub async fn appearance_apply_window_material(
    app: AppHandle,
    material: String,
    dark: bool,
) -> Result<AppliedWindowMaterial, OmniError> {
    let caps = detect_capabilities();
    let normalized = normalize_material(&material);
    if normalized != "none" && !caps.supported.iter().any(|s| s == &normalized) {
        let _ = apply_to_windows(&app, "none", dark);
        return Ok(AppliedWindowMaterial {
            applied: "none".into(),
            fallback_reason: Some(format!("当前系统不支持所选窗口材质：{normalized}")),
        });
    }
    match apply_to_windows(&app, &normalized, dark) {
        Ok(()) => Ok(AppliedWindowMaterial {
            applied: normalized,
            fallback_reason: None,
        }),
        Err(e) => {
            let _ = apply_to_windows(&app, "none", dark);
            Ok(AppliedWindowMaterial {
                applied: "none".into(),
                fallback_reason: Some(e),
            })
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalizes_material_names() {
        assert_eq!(normalize_material("mica"), "mica");
        assert_eq!(normalize_material(" MICA-ALT "), "mica-alt");
        assert_eq!(normalize_material("tabbed"), "mica-alt");
        assert_eq!(normalize_material("acrylic"), "acrylic");
        assert_eq!(normalize_material("blur"), "blur");
        assert_eq!(normalize_material("unknown"), "none");
        assert_eq!(normalize_material(""), "none");
    }

    #[test]
    fn windows_11_22h2_supports_all_effects() {
        let caps = capabilities_for("windows", Some(22631));
        assert_eq!(
            caps.supported,
            vec!["none", "mica", "mica-alt", "acrylic", "blur"]
        );
        assert!(caps.notes.is_none());
    }

    #[test]
    fn windows_11_21h2_without_tabbed() {
        let caps = capabilities_for("windows", Some(22000));
        assert_eq!(caps.supported, vec!["none", "mica", "acrylic", "blur"]);
        assert!(caps.notes.is_some());
    }

    #[test]
    fn windows_10_only_blur_and_acrylic() {
        let caps = capabilities_for("windows", Some(19045));
        assert_eq!(caps.supported, vec!["none", "acrylic", "blur"]);
        assert!(caps.notes.is_some());
        let old = capabilities_for("windows", Some(17134));
        assert_eq!(old.supported, vec!["none"]);
    }

    #[test]
    fn linux_only_supports_none() {
        let caps = capabilities_for("linux", None);
        assert_eq!(caps.supported, vec!["none"]);
        assert!(caps.notes.is_some());
    }

    #[test]
    fn target_window_labels() {
        assert!(is_target_window("main"));
        assert!(is_target_window("workspace-abc123"));
        assert!(is_target_window("module-database"));
        assert!(!is_target_window("splash"));
        assert!(!is_target_window("quick-launcher"));
    }
}
