//! Detect the desktop UI scale so GPUI logical pixels match GTK/GNOME.
//!
//! Round 9 shots were 1920x1200 captures of a 1280x800 logical screen (~1.5x).
//! A 360px dialog measured ~360 device pixels, i.e. GPUI used scale 1.0 and
//! 13px type looked like ~8–9px. GPUI's X11 path honors `GPUI_X11_SCALE_FACTOR`
//! (then Xft.dpi, then RandR mm). This module sets that env, when unset, from
//! the same class of signals a Linux desktop already exposes.

use std::path::PathBuf;
use std::process::Command;

/// Applied / detected scale, if any. `source` is a short label for logs.
#[derive(Debug, Clone, PartialEq)]
pub struct ScaleDecision {
    pub factor: f32,
    pub source: &'static str,
    pub wrote_env: bool,
}

pub fn apply_detected_scale() -> Option<ScaleDecision> {
    if let Some(existing) = std::env::var("GPUI_X11_SCALE_FACTOR")
        .ok()
        .and_then(|v| parse_scale_token(&v))
    {
        return Some(ScaleDecision {
            factor: existing,
            source: "GPUI_X11_SCALE_FACTOR",
            wrote_env: false,
        });
    }
    if let Some(existing) = std::env::var("OMNIPANEL_NATIVE_SCALE")
        .ok()
        .and_then(|v| parse_scale_token(&v))
    {
        set_gpui_scale(existing);
        return Some(ScaleDecision {
            factor: existing,
            source: "OMNIPANEL_NATIVE_SCALE",
            wrote_env: true,
        });
    }
    let found = detect_scale_from_environment();
    if let Some((factor, source)) = found {
        if (factor - 1.0).abs() > 0.05 {
            set_gpui_scale(factor);
            return Some(ScaleDecision {
                factor,
                source,
                wrote_env: true,
            });
        }
        // A detected 1.0 is not proof the desktop is 1.0. Round 10's first
        // GUI launch stayed at window.scale_factor=1.0 until the user set
        // GPUI_X11_SCALE_FACTOR=1.5 explicitly. Fall through to the
        // launcher/file override rather than claiming detect succeeded.
    }
    if let Some((factor, source)) = read_scale_file() {
        set_gpui_scale(factor);
        return Some(ScaleDecision {
            factor,
            source,
            wrote_env: true,
        });
    }
    None
}

/// Explicit override files — not desktop auto-detect. The launcher writes
/// or relies on these so this environment can keep 1.5 without changing
/// system GNOME/X11 settings.
fn read_scale_file() -> Option<(f32, &'static str)> {
    let mut candidates: Vec<(PathBuf, &'static str)> = Vec::new();
    if let Some(home) = std::env::var_os("OMNIPANEL_NATIVE_HOME") {
        candidates.push((
            PathBuf::from(home).join("gui-scale"),
            "OMNIPANEL_NATIVE_HOME/gui-scale",
        ));
    }
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            candidates.push((dir.join("gui-scale"), "exe-dir/gui-scale"));
        }
    }
    for (path, source) in candidates {
        if let Ok(text) = std::fs::read_to_string(&path) {
            if let Some(factor) = parse_scale_token(&text) {
                return Some((factor, source));
            }
        }
    }
    None
}

fn set_gpui_scale(factor: f32) {
    // Safety: called once before the GPUI application starts, from the main thread.
    unsafe {
        std::env::set_var("GPUI_X11_SCALE_FACTOR", format!("{factor}"));
    }
}

pub fn detect_scale_from_environment() -> Option<(f32, &'static str)> {
    if let Some(v) = std::env::var("GDK_SCALE")
        .ok()
        .and_then(|v| parse_scale_token(&v))
    {
        let dpi = std::env::var("GDK_DPI_SCALE")
            .ok()
            .and_then(|v| parse_scale_token(&v))
            .unwrap_or(1.0);
        let factor = snap_scale(v * dpi);
        if factor > 0.0 {
            return Some((factor, "GDK_SCALE"));
        }
    }
    if let Some(v) = std::env::var("QT_SCALE_FACTOR")
        .ok()
        .and_then(|v| parse_scale_token(&v))
    {
        return Some((snap_scale(v), "QT_SCALE_FACTOR"));
    }
    if let Some(text) = run_cmd(&["xrdb", "-query"]) {
        if let Some(dpi) = parse_xrdb_dpi(&text) {
            return Some((snap_scale(dpi / 96.0), "Xft.dpi"));
        }
    }
    if let Some(text) = run_cmd(&[
        "gsettings",
        "get",
        "org.gnome.desktop.interface",
        "text-scaling-factor",
    ]) {
        if let Some(v) = parse_gsettings_number(&text) {
            if (v - 1.0).abs() > 0.05 {
                return Some((snap_scale(v), "gsettings text-scaling-factor"));
            }
        }
    }
    if let Some(text) = run_cmd(&[
        "gsettings",
        "get",
        "org.gnome.desktop.interface",
        "scaling-factor",
    ]) {
        if let Some(v) = parse_gsettings_number(&text) {
            if v >= 2.0 {
                return Some((snap_scale(v), "gsettings scaling-factor"));
            }
        }
    }
    #[cfg(windows)]
    {
        if let Some(found) = detect_windows_scale() {
            return Some(found);
        }
    }
    None
}

#[cfg(windows)]
fn detect_windows_scale() -> Option<(f32, &'static str)> {
    #[link(name = "user32")]
    unsafe extern "system" {
        fn GetDpiForSystem() -> u32;
    }
    let dpi = unsafe { GetDpiForSystem() };
    if dpi == 0 {
        return None;
    }
    let factor = snap_scale(dpi as f32 / 96.0);
    if factor > 0.0 {
        Some((factor, "GetDpiForSystem"))
    } else {
        None
    }
}

pub fn parse_scale_token(raw: &str) -> Option<f32> {
    let s = raw.trim();
    if s.is_empty() || s.eq_ignore_ascii_case("randr") {
        return None;
    }
    let v: f32 = s.parse().ok()?;
    if v.is_sign_positive() && v.is_normal() && v >= 0.5 && v <= 4.0 {
        Some(v)
    } else {
        None
    }
}

pub fn parse_xrdb_dpi(text: &str) -> Option<f32> {
    for line in text.lines() {
        let line = line.trim();
        let (key, rest) = line.split_once(':')?;
        if key.trim().eq_ignore_ascii_case("Xft.dpi") {
            let v: f32 = rest.trim().parse().ok()?;
            if v.is_sign_positive() && v.is_normal() {
                return Some(v);
            }
        }
    }
    None
}

pub fn parse_gsettings_number(text: &str) -> Option<f32> {
    let s = text
        .trim()
        .trim_start_matches("uint32")
        .trim_start_matches("double")
        .trim()
        .trim_matches('\'')
        .trim_matches('"');
    let v: f32 = s.parse().ok()?;
    if v.is_sign_positive() && v.is_normal() {
        Some(v)
    } else {
        None
    }
}

/// Keep common desktop factors (1, 1.25, 1.5, 2, …) instead of noisy floats.
fn snap_scale(v: f32) -> f32 {
    let snapped = (v * 4.0).round() / 4.0;
    if snapped < 0.5 {
        v
    } else {
        snapped
    }
}

fn run_cmd(cmd: &[&str]) -> Option<String> {
    let out = Command::new(cmd[0]).args(&cmd[1..]).output().ok()?;
    if !out.status.success() {
        return None;
    }
    let text = String::from_utf8_lossy(&out.stdout).into_owned();
    if text.trim().is_empty() {
        None
    } else {
        Some(text)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn xrdb_dpi_144_is_1_5() {
        let text = "Xft.antialias:\t1\nXft.dpi:\t144\nXft.hinting:\t1\n";
        assert_eq!(parse_xrdb_dpi(text), Some(144.0));
        assert!((snap_scale(144.0 / 96.0) - 1.5).abs() < f32::EPSILON);
    }

    #[test]
    fn gsettings_variants() {
        assert_eq!(parse_gsettings_number("1.5\n"), Some(1.5));
        assert_eq!(parse_gsettings_number("uint32 2"), Some(2.0));
        assert_eq!(parse_gsettings_number("double 1.25"), Some(1.25));
    }

    #[test]
    fn rejects_junk_scale() {
        assert_eq!(parse_scale_token("randr"), None);
        assert_eq!(parse_scale_token(""), None);
        assert_eq!(parse_scale_token("-1"), None);
        assert_eq!(parse_scale_token("1.5"), Some(1.5));
    }
}
