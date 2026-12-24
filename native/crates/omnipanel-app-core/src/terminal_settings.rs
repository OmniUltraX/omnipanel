//! Native-only nonsecret subset of official 0.8.70 settingsStore / SettingsPanel.
//! Font options: family, sizes 11/12/13/14/15/16/18, line-height 1.2–1.8.
//! Cursor style/blink and scrollback options match official SettingsPanel.
//! Native compatibility defaults preserve the accepted 12px DejaVu/17px geometry;
//! official Cascadia 13/1.6 remains selectable, not silently imposed on old users.
//! New cursor/scrollback fields default to official values (bar, blink, 10000).
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

pub const SCROLLBACK_OPTIONS: [u32; 4] = [1_000, 5_000, 10_000, 50_000];
pub const DEFAULT_SCROLLBACK_LINES: u32 = 10_000;
pub const CURSOR_BLINK_HALF_MS: u64 = 500;

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "lowercase")]
pub enum CursorStyle {
    Block,
    #[default]
    Bar,
    Underline,
}

impl CursorStyle {
    pub const ALL: [CursorStyle; 3] = [CursorStyle::Block, CursorStyle::Bar, CursorStyle::Underline];
    pub fn as_label(self) -> &'static str {
        match self {
            CursorStyle::Block => "块",
            CursorStyle::Bar => "竖线",
            CursorStyle::Underline => "下划线",
        }
    }
    pub fn as_key(self) -> &'static str {
        match self {
            CursorStyle::Block => "block",
            CursorStyle::Bar => "bar",
            CursorStyle::Underline => "underline",
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default, deny_unknown_fields)]
pub struct TerminalSettings {
    pub font_family: String,
    pub font_size: f32,
    pub line_height: f32,
    pub completion_root: Option<PathBuf>,
    pub cursor_style: CursorStyle,
    pub cursor_blink: bool,
    pub scrollback_lines: u32,
    /// Official 0.8.70 `terminalCopyOnSelect`. Default off, same as official.
    pub copy_on_select: bool,
    /// Official 0.8.70 `terminalHistoryPersist`. Default on, same as official.
    pub history_persist: bool,
}

impl Default for TerminalSettings {
    fn default() -> Self {
        Self {
            font_family: "DejaVu Sans Mono".into(),
            font_size: 12.,
            line_height: 17. / 12.,
            completion_root: None,
            cursor_style: CursorStyle::Bar,
            cursor_blink: true,
            scrollback_lines: DEFAULT_SCROLLBACK_LINES,
            copy_on_select: false,
            history_persist: true,
        }
    }
}

impl TerminalSettings {
    pub fn validate(&self) -> Result<(), String> {
        if self.font_family.trim().is_empty()
            || self.font_family.len() > 128
            || self.font_family.chars().any(char::is_control)
        {
            return Err("字体family须为非空已安装等宽字体名（最多128字节）".into());
        }
        if ![11., 12., 13., 14., 15., 16., 18.].contains(&self.font_size) {
            return Err("字号须为旧版选项：11/12/13/14/15/16/18".into());
        }
        if !self.line_height.is_finite() || !(1.2..=1.8).contains(&self.line_height) {
            return Err("行高倍率须为1.2至1.8的有限数值；旧版预设1.2/1.4/1.6/1.8".into());
        }
        if !SCROLLBACK_OPTIONS.contains(&self.scrollback_lines) {
            return Err("回滚行数须为旧版选项：1000/5000/10000/50000".into());
        }
        Ok(())
    }
}

/// Windows 的 `canonicalize` 会返回 `\\?\C:\...` 形式的 verbatim 路径；
/// 去掉前缀，保证保存/比较的值与用户输入和环境变量里的普通路径一致。
fn normalize_canonical_path(path: PathBuf) -> PathBuf {
    #[cfg(windows)]
    {
        let text = path.to_string_lossy();
        if let Some(rest) = text.strip_prefix(r"\\?\UNC\") {
            return PathBuf::from(format!(r"\\{rest}"));
        }
        if let Some(rest) = text.strip_prefix(r"\\?\") {
            return PathBuf::from(rest);
        }
    }
    path
}

pub fn canonical_root(value: &str) -> Result<Option<PathBuf>, String> {
    if value.trim().is_empty() {
        return Ok(None);
    }
    let path = Path::new(value.trim());
    if !path.is_absolute() {
        return Err("补全根须为绝对目录；留空禁用".into());
    }
    if value.chars().any(char::is_control) {
        return Err("补全根不可含控制字符".into());
    }
    let path = normalize_canonical_path(
        path.canonicalize()
            .map_err(|e| format!("补全根canonical校验失败：{e}"))?,
    );
    if !path.is_dir() {
        return Err("补全根必须是已存在目录".into());
    }
    if path.parent().is_none() {
        return Err("不可把整个文件系统 / 设为补全范围，请选明确的工作目录".into());
    }
    Ok(Some(path))
}

/// Environment overrides saved UI scope, including an invalid/empty override
/// disabling completion. NEVER silently fall back to another directory.
pub fn effective_scope(saved: Option<&Path>, env: Option<&str>) -> Result<Option<PathBuf>, String> {
    match env {
        Some(value) => canonical_root(value),
        None => saved
            .map(|p| canonical_root(&p.to_string_lossy()))
            .unwrap_or(Ok(None)),
    }
}

pub fn settings_path(root: &Path) -> PathBuf {
    root.join("terminal-settings.json")
}

/// Temp file next to the settings JSON. Must be a legal Windows path (no ':').
pub fn settings_tmp_path(root: &Path) -> PathBuf {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    root.join(format!(
        "terminal-settings.{}.{}.tmp",
        std::process::id(),
        nanos
    ))
}

pub fn load(root: &Path) -> Result<TerminalSettings, String> {
    let path = settings_path(root);
    if !path.exists() {
        return Ok(TerminalSettings::default());
    }
    let bytes = std::fs::read(&path).map_err(|e| format!("终端设置读取失败：{e}"))?;
    if bytes.len() > 16384 {
        return Err("终端设置文件超出16KiB限制".into());
    }
    let s: TerminalSettings =
        serde_json::from_slice(&bytes).map_err(|e| format!("终端设置格式错误：{e}"))?;
    s.validate()?;
    Ok(s)
}

pub fn save(root: &Path, s: &TerminalSettings) -> Result<(), String> {
    s.validate()?;
    let mut normalized = s.clone();
    normalized.font_family = s.font_family.trim().into();
    normalized.completion_root = effective_scope(s.completion_root.as_deref(), None)?;
    std::fs::create_dir_all(root).map_err(|e| e.to_string())?;
    // unique_history_id uses ':' which is not a legal Windows filename
    // (os error 123). Keep the temp file in the same directory for atomic rename.
    let tmp = settings_tmp_path(root);
    let result = (|| {
        let text = serde_json::to_vec_pretty(&normalized).map_err(|e| e.to_string())?;
        std::fs::write(&tmp, text).map_err(|e| e.to_string())?;
        std::fs::rename(&tmp, settings_path(root)).map_err(|e| e.to_string())
    })();
    if result.is_err() {
        let _ = std::fs::remove_file(tmp);
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn persist_validate_reset_and_env_priority() {
        let root = tempfile::tempdir().unwrap();
        let a = root.path().join("public-a");
        let b = root.path().join("public-b");
        std::fs::create_dir(&a).unwrap();
        std::fs::create_dir(&b).unwrap();
        let mut s = TerminalSettings::default();
        s.font_size = 18.;
        s.cursor_style = CursorStyle::Block;
        s.cursor_blink = false;
        s.scrollback_lines = 1_000;
        s.completion_root = canonical_root(a.to_str().unwrap()).unwrap();
        save(root.path(), &s).unwrap();
        assert_eq!(load(root.path()).unwrap(), s);
        assert_eq!(
            effective_scope(s.completion_root.as_deref(), b.to_str()).unwrap(),
            Some(b)
        );
        assert!(effective_scope(s.completion_root.as_deref(), Some("relative")).is_err());
        assert!(canonical_root("/").is_err());
        assert!(canonical_root("relative").is_err());
        s.font_size = 999.;
        assert!(save(root.path(), &s).is_err());
        assert_eq!(load(root.path()).unwrap().font_size, 18.);
        s = TerminalSettings::default();
        save(root.path(), &s).unwrap();
        assert_eq!(load(root.path()).unwrap(), s);
    }

    #[test]
    fn old_settings_json_without_cursor_fields_loads_official_defaults() {
        let root = tempfile::tempdir().unwrap();
        std::fs::write(
            settings_path(root.path()),
            br#"{
  "font_family": "Liberation Mono",
  "font_size": 18.0,
  "line_height": 1.8,
  "completion_root": null
}"#,
        )
        .unwrap();
        let s = load(root.path()).unwrap();
        assert_eq!(s.font_family, "Liberation Mono");
        assert_eq!(s.font_size, 18.);
        assert_eq!(s.cursor_style, CursorStyle::Bar);
        assert!(s.cursor_blink);
        assert_eq!(s.scrollback_lines, 10_000);
        assert!(!s.copy_on_select, "missing copy_on_select must default to official false");
        assert!(s.history_persist, "missing history_persist must default to official true");
    }

    #[test]
    fn settings_tmp_path_is_windows_safe() {
        let root = Path::new(r"C:\Users\example\isolated");
        let tmp = settings_tmp_path(root);
        let name = tmp.file_name().unwrap().to_string_lossy();
        assert!(tmp.starts_with(root));
        assert!(name.starts_with("terminal-settings."));
        assert!(name.ends_with(".tmp"));
        let illegal = [':', '<', '>', '"', '/', '\\', '|', '?', '*'];
        assert!(
            !name.chars().any(|c| illegal.contains(&c)),
            "illegal windows filename chars in {name}"
        );
    }

    #[test]
    fn copy_on_select_persists_and_defaults_false() {
        let root = tempfile::tempdir().unwrap();
        let mut s = TerminalSettings::default();
        assert!(!s.copy_on_select);
        s.copy_on_select = true;
        save(root.path(), &s).unwrap();
        assert!(load(root.path()).unwrap().copy_on_select);
        s.copy_on_select = false;
        save(root.path(), &s).unwrap();
        assert!(!load(root.path()).unwrap().copy_on_select);
    }

    #[test]
    fn history_persist_defaults_true_and_persists_false() {
        let root = tempfile::tempdir().unwrap();
        let mut s = TerminalSettings::default();
        assert!(s.history_persist);
        s.history_persist = false;
        save(root.path(), &s).unwrap();
        assert!(!load(root.path()).unwrap().history_persist);
        s.history_persist = true;
        save(root.path(), &s).unwrap();
        assert!(load(root.path()).unwrap().history_persist);
    }

    #[test]
    fn invalid_scrollback_is_rejected_and_does_not_write() {
        let root = tempfile::tempdir().unwrap();
        let mut s = TerminalSettings::default();
        s.scrollback_lines = 2_000;
        assert!(s.validate().is_err());
        assert!(save(root.path(), &s).is_err());
        assert!(!settings_path(root.path()).exists());
    }
}
