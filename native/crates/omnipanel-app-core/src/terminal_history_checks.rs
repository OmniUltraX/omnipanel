//! Exact-binary history check: real isolated shells and the extracted official SQL service.
use crate::local_pty_core::{ShellKind, ShellSpec, TerminalConfig};
use crate::terminal_history::{
    command_history_index, main_history_session, unique_history_id, TerminalHistoryStore,
};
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
                    if prompt.is_bare_prompt(&s.plain_text()) {
                        return Ok(());
                    }
                }
                Some(SshLinkEvent::Error(err)) => anyhow::bail!("isolated history PTY: {err}"),
                Some(SshLinkEvent::Exit(_) | SshLinkEvent::Disconnected) | None => {
                    anyhow::bail!("isolated history PTY closed")
                }
                _ => {}
            }
        }
    })
    .await??;
    Ok(())
}
fn shell(root: &std::path::Path, name: &str) -> Result<SshLink> {
    let home = root.join(name);
    std::fs::create_dir_all(&home)?;
    crate::spawn_local_pty(TerminalConfig {
        working_dir: Some(home.to_string_lossy().into_owned()),
        integration_dir: Some(root.join("integration").to_string_lossy().into_owned()),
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
    })
}
pub async fn exercise_terminal_history(paths: NativePaths) -> Result<String> {
    paths.ensure()?;
    let path = paths.root.join("terminal-history.sqlite3");
    ensure!(
        !path.exists(),
        "history selftest requires its own fresh directory"
    );
    let a = shell(&paths.root, "shell-a")?;
    let b = shell(&paths.root, "shell-b")?;
    let result=async {
        let (mut av,mut bv)=(VtTerminal::new(100,28),VtTerminal::new(100,28));
        let(mut ap,mut bp)=(ShellPromptTracker::new(),ShellPromptTracker::new());pump(&a,&mut av,&mut ap).await?;pump(&b,&mut bv,&mut bp).await?;
        let s1=main_history_session("local-shell");let s2=unique_history_id("second-local-tab");
        let store=TerminalHistoryStore::open(&path)?;
        for (link,vt,prompt,session,command,marker) in [(&a,&mut av,&mut ap,s1.as_str(),"printf 'HISTORY-A-CHECK\\n'","HISTORY-A-CHECK"),(&b,&mut bv,&mut bp,s2.as_str(),"printf 'HISTORY-B-CHECK\\n'","HISTORY-B-CHECK")] {
            ensure!(prompt.state==ShellRunState::Idle,"must submit at actual idle prompt");
            let mut bytes=command.as_bytes().to_vec();bytes.push(b'\r');link.write(&bytes)?;prompt.on_user_submit(command);
            ensure!(store.record_submitted(session,"local-shell",command,prompt.cwd.as_deref().unwrap_or(""))?);
            pump(link,vt,prompt).await?;ensure!(prompt.last_exit_code==Some(0),"actual command failed");ensure!(vt.snapshot().plain_text().contains(marker),"actual output missing");
        }
        ensure!(store.terminal_history_counts()?==(2,2));drop(store);
        let reopened=TerminalHistoryStore::open(&path)?;let ar=reopened.terminal_history_load_session(&s1)?;let br=reopened.terminal_history_load_session(&s2)?;
        ensure!(ar.len()==1 && br.len()==1 && ar[0].command.contains("HISTORY-A") && br[0].command.contains("HISTORY-B"),"reopen/session isolation");
        ensure!(command_history_index(&ar,"HSTRYA").len()==1);
        for rejected in [" password=synthetic","-----BEGIN PRIVATE KEY-----","export TOKEN=synthetic","# unapproved request"] {ensure!(!reopened.record_submitted(&s1,"local-shell",rejected,"/")?);}
        reopened.terminal_history_remove_block(&s2,&ar[0].id)?;ensure!(reopened.terminal_history_load_session(&s1)?.len()==1);
        reopened.terminal_history_clear_session(&s1)?;ensure!(reopened.terminal_history_load_session(&s2)?.len()==1);reopened.terminal_history_clear_all()?;ensure!(reopened.terminal_history_counts()?==(0,0));
        Ok::<_,anyhow::Error>(serde_json::json!({"actual_local_pty_commands":true,"sqlite_reopen_persistent":true,"per_tab_scope":true,"scoped_delete_clear":true,"credential_shaped_values_excluded":true,"fuzzy_query":true,"no_external_ssh_or_models":true,"no_gui":true,"feed_search_implemented":false}).to_string())
    }.await;
    a.disconnect().await;
    b.disconnect().await;
    result
}
#[cfg(test)]
mod tests {
    #[cfg(unix)]
    #[tokio::test]
    async fn real_terminal_history_checks_use_isolated_actual_ptys() {
        let dir = tempfile::tempdir().unwrap();
        super::exercise_terminal_history(crate::NativePaths::new(dir.path().to_owned()))
            .await
            .unwrap();
    }
}
