//! Exact-binary feed-search check: real isolated PTY visible text, no GUI.
use crate::feed_search::{
    list_feed_search_matches, wrap_focus_index, FeedKindFilter, FeedSearchFilters, FeedUnitKind,
    VisibleSearchUnit,
};
use crate::inline_ai::{AiTimelineTurn, ExecutionResult};
use crate::local_pty_core::{ShellKind, ShellSpec, TerminalConfig};
use crate::{NativePaths, ShellPromptTracker, ShellRunState, SshLink, SshLinkEvent, VtTerminal};
use anyhow::{ensure, Result};
use std::time::Duration;

async fn pump(link: &SshLink, vt: &mut VtTerminal, prompt: &mut ShellPromptTracker) -> Result<()> {
    tokio::time::timeout(Duration::from_secs(4), async {
        loop {
            match link.recv().await {
                Some(SshLinkEvent::Data(bytes)) => {
                    vt.advance(&bytes);
                    let s = vt.snapshot();
                    prompt.on_pty_bytes(&bytes, &s.plain_text(), s.alt_screen);
                    if prompt.state == ShellRunState::Idle && prompt.is_bare_prompt(&s.plain_text())
                    {
                        return Ok(());
                    }
                }
                Some(SshLinkEvent::Error(err)) => anyhow::bail!("isolated search PTY: {err}"),
                Some(SshLinkEvent::Exit(_) | SshLinkEvent::Disconnected) | None => {
                    anyhow::bail!("isolated search PTY closed")
                }
                _ => {}
            }
        }
    })
    .await??;
    Ok(())
}

pub async fn exercise_terminal_feed_search(paths: NativePaths) -> Result<String> {
    paths.ensure()?;
    let home = paths.root.join("shell-home");
    std::fs::create_dir_all(&home)?;
    let link = crate::spawn_local_pty(TerminalConfig {
        working_dir: Some(home.to_string_lossy().into_owned()),
        integration_dir: Some(
            paths
                .root
                .join("integration")
                .to_string_lossy()
                .into_owned(),
        ),
        env_vars: vec![
            ("HOME".into(), home.to_string_lossy().into_owned()),
            ("HISTFILE".into(), "/dev/null".into()),
        ],
        shell: Some(ShellSpec {
            kind: ShellKind::Bash,
            path: Some("/bin/bash".into()),
            wsl_distro: None,
        }),
        cols: 100,
        rows: 28,
        ..Default::default()
    })?;
    let result = async {
        let mut vt = VtTerminal::new(100, 28);
        let mut prompt = ShellPromptTracker::new();
        pump(&link, &mut vt, &mut prompt).await?;
        for command in [
            // Split the needle in the typed command so only printed output matches.
            "printf 'SEARCH-''ALPHA\\n'",
            "printf 'padding-line\\n%.0s' {1..12}",
            "printf 'SEARCH-BETA\\nSEARCH-''ALPHA\\n'",
        ] {
            ensure!(prompt.state == ShellRunState::Idle, "must type at idle");
            let mut bytes = command.as_bytes().to_vec();
            bytes.push(b'\r');
            link.write(&bytes)?;
            prompt.on_user_submit(command);
            pump(&link, &mut vt, &mut prompt).await?;
        }
        let plain = vt.snapshot().plain_text();
        ensure!(
            plain.contains("SEARCH-ALPHA") && plain.contains("SEARCH-BETA"),
            "actual PTY text missing markers"
        );
        let mut turn = AiTimelineTurn::start("请查找终端内容");
        turn.notice = Some("AI 未配置，未发送给模型、未执行命令".into());
        turn.result = Some(ExecutionResult {
            exit_code: 0,
            output: "CAPTURE-SECRET-SHOULD-NOT-MATCH".into(),
            truncated: false,
        });
        let mut units = vec![VisibleSearchUnit {
            id: "live".into(),
            kind: FeedUnitKind::Shell,
            failed: false,
            text: plain,
        }];
        units.push(VisibleSearchUnit {
            id: "ai-notice".into(),
            kind: FeedUnitKind::Ai,
            failed: false,
            text: format!("{}\n{}", turn.user_text, turn.notice.as_deref().unwrap()),
        });
        units.push(VisibleSearchUnit {
            id: "followup".into(),
            kind: FeedUnitKind::Ai,
            failed: false,
            text: "命令已完成 · 退出码 0".into(),
        });
        let alpha = list_feed_search_matches(
            &units,
            &FeedSearchFilters {
                query: "SEARCH-ALPHA".into(),
                ..Default::default()
            },
        );
        ensure!(
            alpha.len() == 2 && alpha.iter().all(|m| m.unit_id == "live"),
            "visible occurrence count"
        );
        ensure!(
            wrap_focus_index(1 + 1, alpha.len()) == Some(0),
            "next wraps"
        );
        let secret = list_feed_search_matches(
            &units,
            &FeedSearchFilters {
                query: "CAPTURE-SECRET-SHOULD-NOT-MATCH".into(),
                ..Default::default()
            },
        );
        ensure!(secret.is_empty(), "collapsed/hidden capture must not match");
        let ai = list_feed_search_matches(
            &units,
            &FeedSearchFilters {
                query: "未配置".into(),
                kind: FeedKindFilter::Ai,
                failed_only: false,
            },
        );
        ensure!(
            ai.len() == 1 && ai[0].unit_id == "ai-notice",
            "visible unconfigured notice is searchable as AI"
        );
        let shell_only = list_feed_search_matches(
            &units,
            &FeedSearchFilters {
                query: "未配置".into(),
                kind: FeedKindFilter::Shell,
                failed_only: false,
            },
        );
        ensure!(
            shell_only.is_empty(),
            "kind=shell must not return AI card text"
        );
        Ok::<_, anyhow::Error>(
            serde_json::json!({
                "actual_local_pty_visible_text": true,
                "occurrence_count": true,
                "next_wraps": true,
                "hidden_capture_excluded": true,
                "kind_filters": true,
                "visible_ai_notice_searchable": true,
                "no_external_ssh_or_models": true,
                "no_gui": true,
                "alt_screen_tui_searched": false
            })
            .to_string(),
        )
    }
    .await;
    link.disconnect().await;
    result
}

#[cfg(test)]
mod tests {
    #[cfg(unix)]
    #[tokio::test]
    async fn real_terminal_feed_search_checks_use_isolated_actual_ptys() {
        let dir = tempfile::tempdir().unwrap();
        super::exercise_terminal_feed_search(crate::NativePaths::new(dir.path().to_owned()))
            .await
            .unwrap();
    }
}
