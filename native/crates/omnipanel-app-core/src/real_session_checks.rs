//! Live, isolated checks of production transports, no desktop or external target.
use crate::session_transport::*;
use crate::*;
use anyhow::{ensure, Context, Result};
use std::time::Duration;

async fn output(link: &SshLink, needle: &str) -> Result<String> {
    let end = tokio::time::Instant::now() + Duration::from_secs(5);
    let mut data = String::new();
    while tokio::time::Instant::now() < end {
        match tokio::time::timeout_at(end, link.recv()).await {
            Ok(Some(SshLinkEvent::Data(bytes))) => {
                data.push_str(&String::from_utf8_lossy(&bytes));
                if data.contains(needle) {
                    return Ok(data);
                }
            }
            Ok(Some(SshLinkEvent::Error(_))) => anyhow::bail!("PTY transport error"),
            Ok(None) | Err(_) => break,
            _ => {}
        }
    }
    anyhow::bail!(
        "public check marker not observed: {needle}; captured_bytes={}",
        data.len()
    )
}
fn local_config(root: &std::path::Path) -> Result<local_pty_core::TerminalConfig> {
    std::fs::create_dir_all(root)?;
    Ok(local_pty_core::TerminalConfig {
        working_dir: Some(root.to_string_lossy().into_owned()),
        integration_dir: Some(root.join("integration").to_string_lossy().into_owned()),
        env_vars: vec![
            ("HOME".into(), root.to_string_lossy().into_owned()),
            (
                "HISTFILE".into(),
                root.join("history").to_string_lossy().into_owned(),
            ),
            ("TERM".into(), "xterm-256color".into()),
            ("OMNIPANEL_NATIVE_SAFE_STARTUP".into(), "1".into()),
        ],
        // Linux CI exercises a real installed bash, never the fixture SSH path.
        shell: Some(local_pty_core::ShellSpec {
            kind: local_pty_core::ShellKind::Bash,
            path: Some("/bin/bash".into()),
            wsl_distro: None,
        }),
        ..Default::default()
    })
}
fn password_config(fx: &LocalSshFixture, password: &str) -> SshConfig {
    SshConfig {
        host: fx.host.clone(),
        port: fx.port,
        user: fx.user.clone(),
        auth: SshAuth::Password {
            password: password.into(),
        },
        public_ip: None,
    }
}
pub async fn exercise_real_sessions(paths: NativePaths) -> Result<String> {
    let (normal, mut store) = open_session_runtime(paths.clone(), false).await?;
    ensure!(
        normal.fixture().is_none(),
        "normal mode must not start a test server"
    );
    ensure!(
        !paths.fixture_db().exists(),
        "normal mode must not seed the fixture DB"
    );

    ensure!(store.get(LOCAL_SHELL_ID).is_some());
    ensure!(store.get(FIXTURE_SSH_ID).is_none());
    let local = connect_session(
        SessionSpec::Local(local_config(&paths.root.join("local-a"))?),
        80,
        24,
        CancelToken::new(),
    )
    .await?;
    let local2 = connect_session(
        SessionSpec::Local(local_config(&paths.root.join("local-b"))?),
        80,
        24,
        CancelToken::new(),
    )
    .await?;
    let initial = output(&local, "\x1b]133;B").await?;
    let mut vt = VtTerminal::new(80, 24);
    vt.advance(initial.as_bytes());
    let mut tracker = ShellPromptTracker::new();
    tracker.on_pty_bytes(initial.as_bytes(), &vt.snapshot().plain_text(), false);
    ensure!(
        tracker.state == ShellRunState::Idle,
        "real local shell must reach trusted idle"
    );
    ensure!(
        tracker.cwd.as_deref() == Some(paths.root.join("local-a").to_string_lossy().as_ref()),
        "local cwd must come from actual shell OSC7"
    );
    output(&local2, "\x1b]133;B").await?;
    local.write(b"export NATIVE_A_ONLY=owned; printf 'TA%sBA=%s\\n' '' \"$NATIVE_A_ONLY\"\r")?;
    output(&local, "TABA=owned").await?;
    local2.write(b"printf 'TA%sBB=%s\\n' '' \"${NATIVE_A_ONLY-unset}\"\r")?;
    output(&local2, "TABB=unset").await?;
    local.resize(61, 17)?;
    local.write(b"stty size\r")?;
    output(&local, "17 61").await?;
    local.write(b"sleep 60\r")?;
    tokio::time::sleep(Duration::from_millis(150)).await;
    local.write(b"\x03")?;
    output(&local, "]133;D;130").await?;
    local.write(b"printf 'LO%sCAL-RECOVERED\\n' ''\r")?;
    output(&local, "LOCAL-RECOVERED").await?;
    local.write(b"\x1b[200~printf 'NO-AUTO-EXEC'\nprintf 'SECOND'\x1b[201~")?;
    tokio::time::sleep(Duration::from_millis(80)).await;
    // Clear the pasted editable buffer, never Enter it.
    local.write(b"\x15")?;
    local.write(b"printf 'PA%sSTE-CLEARED\\n' ''\r")?;
    output(&local, "PASTE-CLEARED").await?;
    local2.write(b"sleep 60 & printf 'BG%sPID=%s\\n' '' \"$!\"\r")?;
    let background = output(&local2, "BGPID=").await?;
    let pid: i32 = background
        .split("BGPID=")
        .nth(1)
        .context("background pid marker")?
        .chars()
        .take_while(|c| c.is_ascii_digit())
        .collect::<String>()
        .parse()?;
    local.close_now();
    local.disconnect().await;
    local2.disconnect().await;
    let is_running = || {
        let value = std::fs::read_to_string(format!("/proc/{pid}/stat")).unwrap_or_default();
        !value.is_empty()
            && value
                .rsplit_once(") ")
                .is_some_and(|(_, rest)| !rest.starts_with('Z'))
    };
    for _ in 0..100 {
        if !is_running() {
            break;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    ensure!(
        !is_running(),
        "owned background child must stop on local close"
    );
    ensure!(local.is_closed() && local2.is_closed());
    ensure!(local.write(b"must-not-write").is_err());
    let renewed = connect_session(
        SessionSpec::Local(local_config(&paths.root.join("local-a"))?),
        91,
        27,
        CancelToken::new(),
    )
    .await?;
    output(&renewed, "\x1b]133;B").await?;
    renewed.disconnect().await;
    eprintln!(
        "[real-session-check] normal_no_server_db=true local_spawn=true osc133_idle=true cwd_actual=true tabs_isolated=true resize=61x17 ctrl_c_exit=130 recovered=true close_reconnect=true background_child_stopped=true"
    );

    // Isolated generated-key SSH server: never bind/connect22 or user targets.
    let key =
        russh::keys::PrivateKey::random(&mut rand_core::OsRng, russh::keys::Algorithm::Ed25519)?;
    let server = start_ssh_fixture_with_public_key(key.public_key().clone()).await?;
    let pin = probe_key(server.host.clone(), server.port, CancelToken::new()).await?;
    ensure!(pin.starts_with("SHA256:"));
    let rec = store.add_ssh(
        "check-ssh".into(),
        "isolated transport check".into(),
        server.host.clone(),
        server.port,
        server.user.clone(),
        false,
    )?;
    ensure!(
        rec.host_key_sha256.is_none(),
        "probe alone must not trust/persist a key"
    );
    store.trust_host_key(&rec.id, pin.clone())?;
    ensure!(store
        .trust_host_key(&rec.id, "SHA256:different".into())
        .is_err());
    ensure!(connect_verified_ssh(
        password_config(&server, "wrong-test-password"),
        80,
        24,
        pin.clone()
    )
    .await
    .is_err());
    let mut wrong_user = password_config(&server, &server.password);
    wrong_user.user = "unknown-test-user".into();
    ensure!(connect_verified_ssh(wrong_user, 80, 24, pin.clone())
        .await
        .is_err());
    ensure!(connect_verified_ssh(
        password_config(&server, &server.password),
        80,
        24,
        "SHA256:wrong-pin".into()
    )
    .await
    .is_err());
    let ssh = connect_session(
        SessionSpec::Ssh {
            config: password_config(&server, &server.password),
            sha256: pin.clone(),
        },
        80,
        24,
        CancelToken::new(),
    )
    .await?;
    output(&ssh, "\x1b]133;B").await?;
    ssh.write(b"printf 'SS%sH-PASSWORD-OK\\n' ''\r")?;
    output(&ssh, "SSH-PASSWORD-OK").await?;
    ssh.resize(73, 19)?;
    ssh.write(b"stty size\r")?;
    output(&ssh, "19 73").await?;
    ssh.disconnect().await;
    let reconnected = connect_session(
        SessionSpec::Ssh {
            config: password_config(&server, &server.password),
            sha256: pin.clone(),
        },
        80,
        24,
        CancelToken::new(),
    )
    .await?;
    output(&reconnected, "\x1b]133;B").await?;
    reconnected.disconnect().await;
    let mut config = password_config(&server, "");
    let pem = key
        .to_openssh(russh::keys::ssh_key::LineEnding::LF)?
        .to_string();
    let inline = inline_key(&pem.replace('\n', " "))?;
    config.auth = SshAuth::PrivateKey {
        pem: Some(inline),
        key_path: None,
        key_id: None,
        passphrase: None,
    };
    let key_session = connect_verified_ssh(config, 80, 24, pin.clone()).await?;
    output(&key_session, "\x1b]133;B").await?;
    key_session.write(b"printf 'SS%sH-KEY-OK\\n' ''\r")?;
    output(&key_session, "SSH-KEY-OK").await?;
    let wrong_key =
        russh::keys::PrivateKey::random(&mut rand_core::OsRng, russh::keys::Algorithm::Ed25519)?;
    let rejected_key = SshConfig {
        auth: SshAuth::PrivateKey {
            pem: Some(
                wrong_key
                    .to_openssh(russh::keys::ssh_key::LineEnding::LF)?
                    .to_string(),
            ),
            key_path: None,
            key_id: None,
            passphrase: None,
        },
        ..password_config(&server, "")
    };
    ensure!(connect_verified_ssh(rejected_key, 80, 24, pin.clone())
        .await
        .is_err());
    let invalid = SshConfig {
        auth: SshAuth::PrivateKey {
            pem: None,
            key_path: Some("auto".into()),
            key_id: None,
            passphrase: None,
        },
        ..password_config(&server, "")
    };
    ensure!(
        connect_verified_ssh(invalid, 80, 24, pin.clone())
            .await
            .is_err(),
        "auto key discovery forbidden"
    );
    let invalid_pem = SshConfig {
        auth: SshAuth::PrivateKey {
            pem: Some("not-a-key".into()),
            key_path: None,
            key_id: None,
            passphrase: None,
        },
        ..password_config(&server, "")
    };
    ensure!(connect_verified_ssh(invalid_pem, 80, 24, pin.clone())
        .await
        .is_err());
    let raw = std::fs::read_to_string(paths.connections_path())?;
    ensure!(
        !raw.contains(&pem)
            && !raw.contains(&server.password)
            && !raw.contains("wrong-test-password"),
        "credential persistence forbidden"
    );
    // Actual stalled handshake cancellation. Only our temporary loopback port.
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await?;
    let addr = listener.local_addr()?;
    let token = CancelToken::new();
    let trigger = token.clone();
    let accept = tokio::spawn(async move {
        let (_stream, _) = listener.accept().await?;
        tokio::time::sleep(Duration::from_secs(3)).await;
        anyhow::Ok(())
    });
    tokio::spawn(async move {
        tokio::time::sleep(Duration::from_millis(80)).await;
        trigger.cancel();
    });
    let started = tokio::time::Instant::now();
    ensure!(probe_key(addr.ip().to_string(), addr.port(), token)
        .await
        .is_err());
    ensure!(started.elapsed() < Duration::from_secs(1));
    accept.abort();
    let _ = accept.await;
    server.shutdown();
    for _ in 0..100 {
        if key_session.is_closed() {
            break;
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    ensure!(
        key_session.is_closed(),
        "server disconnect must reach client"
    );
    key_session.disconnect().await;
    // Manual reconnect uses the same public connection/pinned auth path.
    // Server stopped is a real connection failure, never a fixture fallback.
    ensure!(tokio::time::timeout(
        Duration::from_secs(3),
        connect_verified_ssh(password_config(&server, &server.password), 80, 24, pin)
    )
    .await?
    .is_err());
    eprintln!(
        "[real-session-check] generic_ssh_password=true generated_pem=true reconnect=true wrong_password_user_key_pem_pin_rejected=true trust_requires_explicit_save=true key_change_no_overwrite=true stalled_probe_cancel=true server_outage_reported=true secrets_not_persisted=true no_user_keys_read=true"
    );
    Ok("real-local-pty and generic pinned SSH isolated checks passed; not GUI or real-server/provider acceptance".into())
}
#[cfg(test)]
mod tests {
    #[cfg(unix)]
    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn production_local_and_generic_ssh_isolated() {
        let dir = tempfile::tempdir().unwrap();
        super::exercise_real_sessions(crate::NativePaths::new(dir.path().to_path_buf()))
            .await
            .unwrap();
    }
}
