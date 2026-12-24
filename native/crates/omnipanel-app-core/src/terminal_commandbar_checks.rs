//! Exact-binary current-transport commandbar checks, no GUI or external targets.
use crate::commandbar::*;
use crate::local_pty_core::{ShellKind, ShellSpec, TerminalConfig};
use crate::terminal_history::TerminalHistoryStore;
use crate::*;
use anyhow::{ensure, Result};
use std::time::Duration;
async fn pump(
    link: &SshLink,
    vt: &mut VtTerminal,
    prompt: &mut ShellPromptTracker,
) -> Result<String> {
    let mut data = Vec::new();
    tokio::time::timeout(Duration::from_secs(5), async {
        loop {
            match link.recv().await {
                Some(SshLinkEvent::Data(b)) => {
                    data.extend(&b);
                    vt.advance(&b);
                    let snap = vt.snapshot();
                    prompt.on_pty_bytes(&b, &snap.plain_text(), snap.alt_screen);
                    if prompt.state == ShellRunState::Idle
                        && prompt.is_bare_prompt(&snap.plain_text())
                    {
                        return Ok::<(), anyhow::Error>(());
                    }
                }
                Some(SshLinkEvent::Error(e)) => anyhow::bail!("isolated commandbar PTY: {e}"),
                Some(SshLinkEvent::Disconnected | SshLinkEvent::Exit(_)) | None => {
                    anyhow::bail!("isolated commandbar PTY closed")
                }
                _ => {}
            }
        }
    })
    .await??;
    Ok(String::from_utf8(data)?)
}
pub async fn exercise_commandbar(paths: NativePaths) -> Result<String> {
    paths.ensure()?;
    let home = paths.root.join("shell-home");
    std::fs::create_dir_all(&home)?;
    let local = spawn_local_pty(TerminalConfig {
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
    let server = start_local_ssh_fixture().await?;
    let pin =
        session_transport::probe_key(server.host.clone(), server.port, CancelToken::new()).await?;
    let ssh = connect_verified_ssh(
        SshConfig {
            host: server.host.clone(),
            port: server.port,
            user: server.user.clone(),
            auth: SshAuth::Password {
                password: server.password.clone(),
            },
            public_ip: None,
        },
        100,
        28,
        pin,
    )
    .await?;
    let result=async {
        let history=TerminalHistoryStore::open(&paths.root.join("commandbar-history.sqlite3"))?;
        for (index,link,cmd,marker,exit) in [
            (0,&local,r#"printf '%s\n' 'LOCAL甲🙂'"#,"LOCAL甲🙂",0),
            (1,&ssh,r#"printf '%s\n' 'SSH乙🙂'; false"#,"SSH乙🙂",1),
        ] {
            let mut vt=VtTerminal::new(100,28);let mut prompt=ShellPromptTracker::new();pump(link,&mut vt,&mut prompt).await?;
            let intent=commandbar_intent(cmd);ensure!(intent==CommandBarIntent::Shell(cmd.into()),"command must route shell");
            write_commandbar_shell(link,&mut prompt,cmd)?;
            let data=pump(link,&mut vt,&mut prompt).await?;
            ensure!(data.contains(&format!("{marker}\r\n")),"exact UTF8 actual stdout");
            ensure!(prompt.last_exit_code==Some(exit),"actual OSC exit");
            let sid=format!("commandbar-{index}");ensure!(history.record_submitted(&sid,&format!("connection-{index}"),cmd,"")?,"history retained");
            let rows=history.terminal_history_load_session(&sid)?;ensure!(rows.len()==1 && rows[0].command==cmd,"exact command/session history");
            // Pure classification never writes NL; unknown/busy writer is fail-closed.
            ensure!(matches!(commandbar_intent("# printf NOT-SHELL"),CommandBarIntent::Ai(_)),"explicit AI intent");
            ensure!(matches!(commandbar_intent("帮我解释输出"),CommandBarIntent::Ai(_)),"NL intent");
            for state in [ShellRunState::Busy,ShellRunState::Unknown] {prompt.state=state;ensure!(write_commandbar_shell(link,&mut prompt,"printf NEVER-GUARD").is_err(),"busy/unknown rejected");}
        }
        ensure!(history.terminal_history_counts()?.1==2,"history tab scope");
        Ok::<_,anyhow::Error>(serde_json::json!({"real_local_and_generated_high_port_ssh":true,"shared_production_commandbar_writer":true,"utf8_stdout_and_actual_exit":true,"command_only_history_per_session":true,"explicit_ai_and_nl_not_shell":true,"busy_unknown_reject":true,"no_gui":true,"external_model":false}).to_string())
    }.await;
    local.disconnect().await;
    ssh.disconnect().await;
    server.shutdown();
    result
}
#[cfg(test)]
mod tests {
    #[cfg(unix)]
    #[tokio::test]
    async fn exact_commandbar_uses_real_local_and_generated_ssh() {
        let dir = tempfile::tempdir().unwrap();
        super::exercise_commandbar(crate::NativePaths::new(dir.path().to_owned()))
            .await
            .unwrap();
    }
}
