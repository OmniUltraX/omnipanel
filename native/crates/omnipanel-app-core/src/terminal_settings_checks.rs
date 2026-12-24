//! Exact artifact settings-store / real scoped-directory checks. Actual installed
//! font rendering and kernel PTY reflow are covered by the real-font GPUI test,
//! not represented by fabricated metrics in this headless check.
use crate::{
    NativePaths,
    command_completion::{self, Context},
    terminal_settings::{self as settings, TerminalSettings},
};
use anyhow::{Result, ensure};
pub fn exercise_settings(paths: NativePaths) -> Result<String> {
    let root = &paths.root;
    std::fs::create_dir_all(root)?;
    let a = root.join("public-a 中文");
    let b = root.join("public-b");
    std::fs::create_dir_all(&a)?;
    std::fs::create_dir_all(&b)?;
    std::fs::write(a.join("only-a 中文.txt"), "public temporary data\n")?;
    std::fs::write(b.join("only-b.txt"), "public temporary data\n")?;
    let defaults = settings::load(root).map_err(anyhow::Error::msg)?;
    ensure!(
        defaults.completion_root.is_none(),
        "default scope must be disabled"
    );
    ensure!(
        settings::canonical_root("/").is_err() && settings::canonical_root("relative").is_err()
    );
    ensure!(settings::canonical_root(a.join("only-a 中文.txt").to_str().unwrap()).is_err());
    let saved = TerminalSettings {
        font_family: "Cascadia Code".into(),
        font_size: 13.,
        line_height: 1.6,
        completion_root: settings::canonical_root(a.to_str().unwrap())
            .map_err(anyhow::Error::msg)?,
        cursor_style: settings::CursorStyle::Underline,
        cursor_blink: false,
        scrollback_lines: 1_000,
        copy_on_select: true,
        history_persist: false,
    };
    settings::save(root, &saved).map_err(anyhow::Error::msg)?;
    ensure!(settings::load(root).map_err(anyhow::Error::msg)? == saved);
    for invalid in [
        TerminalSettings {
            font_size: 999.,
            ..saved.clone()
        },
        TerminalSettings {
            line_height: f32::NAN,
            ..saved.clone()
        },
        TerminalSettings {
            font_family: "\n".into(),
            ..saved.clone()
        },
        TerminalSettings {
            scrollback_lines: 2_000,
            ..saved.clone()
        },
    ] {
        ensure!(settings::save(root, &invalid).is_err());
        ensure!(settings::load(root).map_err(anyhow::Error::msg)? == saved);
    }
    let context = Context {
        input: "cat ".into(),
        cursor: 4,
        cwd: a.display().to_string(),
        local: true,
    };
    let listed = command_completion::paths(&context, saved.completion_root.as_deref())
        .map_err(anyhow::Error::msg)?;
    ensure!(listed.len() == 1 && listed[0].label == "only-a 中文.txt");
    let env = settings::effective_scope(saved.completion_root.as_deref(), b.to_str())
        .map_err(anyhow::Error::msg)?;
    ensure!(env.as_deref() == Some(b.as_path()));
    ensure!(command_completion::paths(&context, env.as_deref()).is_err());
    let other = Context {
        cwd: b.display().to_string(),
        ..context
    };
    let listed = command_completion::paths(&other, env.as_deref()).map_err(anyhow::Error::msg)?;
    ensure!(listed.len() == 1 && listed[0].label == "only-b.txt");
    ensure!(settings::effective_scope(saved.completion_root.as_deref(), Some("relative")).is_err());
    ensure!(
        settings::effective_scope(saved.completion_root.as_deref(), Some(""))
            .map_err(anyhow::Error::msg)?
            .is_none()
    );
    settings::save(root, &TerminalSettings::default()).map_err(anyhow::Error::msg)?;
    ensure!(settings::load(root).map_err(anyhow::Error::msg)? == defaults);
    Ok(serde_json::to_string_pretty(
        &serde_json::json!({"native_settings_roundtrip_invalid_no_write_reset":true,"actual_scoped_directory_metadata":true,"env_override_empty_invalid_fail_closed":true,"production_config_read":false,"gui_launched":false,"font_and_real_stty_evidence":"separate GPUI TestPlatform with actual installed CosmicTextSystem; not inferred by this headless check","remaining":"gpuAccel/autoLs/tmux/SFTP and other official terminal settings not migrated","cursor_style_blink_scrollback":true,"copy_on_select":true,"history_persist":true}),
    )?)
}
#[cfg(test)]
mod tests {
    #[test]
    fn exact_settings_exercise() {
        let d = tempfile::tempdir().unwrap();
        super::exercise_settings(crate::NativePaths::new(d.path().into())).unwrap();
    }
}
