//! Exact production-binary completion provider checks; GPUI keys are tested
//! separately by NativeApp regressions. Everything lives under the supplied root.
use crate::{
    command_completion as c,
    commandbar::*,
    local_pty_core::{ShellKind, ShellSpec, TerminalConfig},
    terminal_history::TerminalHistoryStore,
    *,
};
use anyhow::{Result, ensure};
use std::time::Duration;
async fn idle(
    link: &SshLink,
    vt: &mut VtTerminal,
    prompt: &mut ShellPromptTracker,
) -> Result<String> {
    let mut bytes = Vec::new();
    tokio::time::timeout(Duration::from_secs(5), async {
        loop {
            match link.recv().await {
                Some(SshLinkEvent::Data(b)) => {
                    bytes.extend(&b);
                    vt.advance(&b);
                    let snap = vt.snapshot();
                    prompt.on_pty_bytes(&b, &snap.plain_text(), snap.alt_screen);
                    if prompt.state == ShellRunState::Idle
                        && prompt.is_bare_prompt(&snap.plain_text())
                    {
                        return Ok::<(), anyhow::Error>(());
                    }
                }
                Some(SshLinkEvent::Error(e)) => anyhow::bail!("completion PTY: {e}"),
                Some(SshLinkEvent::Disconnected | SshLinkEvent::Exit(_)) | None => {
                    anyhow::bail!("completion PTY closed")
                }
                _ => {}
            }
        }
    })
    .await??;
    Ok(String::from_utf8(bytes)?)
}
pub async fn exercise_completion(paths: NativePaths) -> Result<String> {
    paths.ensure()?;
    let home = paths.root.join("public-cwd");
    std::fs::create_dir_all(home.join("folder"))?;
    std::fs::write(home.join("space 中文.txt"), "PUBLIC-COMPLETION-CONTENT\n")?;
    std::fs::write(home.join("folder/inside.txt"), "PUBLIC-INSIDE\n")?;
    let link = spawn_local_pty(TerminalConfig {
        working_dir: Some(home.display().to_string()),
        integration_dir: Some(paths.root.join("integration").display().to_string()),
        env_vars: vec![
            ("HOME".into(), home.display().to_string()),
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
    let result=async{
        let mut vt=VtTerminal::new(100,28);let mut prompt=ShellPromptTracker::new();idle(&link,&mut vt,&mut prompt).await?;
        ensure!(prompt.cwd.as_deref()==home.to_str(),"real OSC cwd");
        let history_path=paths.root.join("completion-history.sqlite3");let history=TerminalHistoryStore::open(&history_path)?;
        let command="printf 'PUBLIC-SAVED-COMMAND\\n'";
        write_commandbar_shell(&link,&mut prompt,command)?;ensure!(idle(&link,&mut vt,&mut prompt).await?.contains("PUBLIC-SAVED-COMMAND\r\n"));
        history.record_submitted("completion-session","local",command,&home.display().to_string())?;
        drop(history);let history=TerminalHistoryStore::open(&history_path)?;
        let records=history.terminal_history_load_session("completion-session")?;
        let mut context=c::Context{input:"printf".into(),cursor:6,cwd:prompt.cwd.clone().unwrap(),local:true};
        let saved=c::synchronous(&context,&records);ensure!(saved.iter().any(|r|r.source=="history"&&r.insert==command),"real saved history after reopen");
        let mut duplicates=records.clone();duplicates.extend(records.clone());ensure!(c::synchronous(&context,&duplicates).iter().filter(|r|r.source=="history").count()==1,"history dedup");
        let writes=link.write_attempt_count();
        let (draft,_)=c::apply(&context.input,&saved[0]).unwrap();ensure!(draft==command);
        context.input="cat ".into();context.cursor=4;
        let rows=c::paths(&context,Some(&home)).map_err(anyhow::Error::msg)?;
        ensure!(rows.len()==2 && rows[0].label=="space 中文.txt","files-first actual directory listing");
        let (draft,_)=c::apply(&context.input,&rows[0]).unwrap();ensure!(draft=="cat 'space 中文.txt'");
        ensure!(matches!(commandbar_intent(&draft),CommandBarIntent::Shell(_)),"quoted CJK file remains shell");
        ensure!(tokio::time::timeout(Duration::from_millis(100),link.recv()).await.is_err(),"acceptance produced no PTY bytes");
        ensure!(history.terminal_history_counts()?.1==1,"acceptance did not save history");
        ensure!(link.write_attempt_count()==writes,"acceptance did not even attempt PTY write");
        // A SECOND, explicit submission, not candidate acceptance, reads the file.
        write_commandbar_shell(&link,&mut prompt,&draft)?;ensure!(idle(&link,&mut vt,&mut prompt).await?.contains("PUBLIC-COMPLETION-CONTENT\r\n"),"accepted quoted filename is executable when explicitly submitted");
        write_commandbar_shell(&link,&mut prompt,"cd folder")?;idle(&link,&mut vt,&mut prompt).await?;
        context.cwd=prompt.cwd.clone().unwrap();ensure!(context.cwd==home.join("folder").display().to_string());
        let rows=c::paths(&context,Some(&home)).map_err(anyhow::Error::msg)?;ensure!(rows.len()==1 && rows[0].label=="inside.txt","actual cwd change");
        context.input="cat NO-PUBLIC-MATCH-9765".into();context.cursor=context.input.len();ensure!(c::paths(&context,Some(&home)).map_err(anyhow::Error::msg)?.is_empty());
        context.input="cat ".into();context.cursor=4;context.local=false;
        ensure!(c::paths(&context,Some(&home)).unwrap_err().contains("SFTP unsupported"),"remote must not scan local filesystem");
        context.local=true;ensure!(c::paths(&context,None).unwrap_err().contains("COMPLETION_ROOT"),"no implicit production HOME scan");
        context.input="cat ../../".into();context.cursor=context.input.len();ensure!(c::paths(&context,Some(&home)).unwrap_err().contains("超出"),"scope escape rejected");
        Ok::<_,anyhow::Error>(serde_json::json!({"real_local_pty_cwd":true,"saved_history_reopen_dedup":true,"actual_paths_spaces_cjk":true,"candidate_accept_no_pty_output_or_history":true,"explicit_second_submit_reads_real_file":true,"actual_cwd_switch":true,"empty_results":true,"remote_sftp_explicit_unsupported":true,"explicit_scope_no_production_home":true,"gpui_in_separate_tests":true,"no_gui":true}).to_string())
    }.await;
    link.disconnect().await;
    result
}
#[cfg(test)]
mod tests {
    #[cfg(unix)]
    #[tokio::test]
    async fn exact_completion_real_pty_provider_slice() {
        let root = tempfile::tempdir().unwrap();
        super::exercise_completion(crate::NativePaths::new(root.path().to_owned()))
            .await
            .unwrap();
    }
}
