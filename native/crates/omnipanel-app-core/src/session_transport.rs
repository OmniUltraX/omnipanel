//! Real-session entry points. No network/fixture/model is started by reading config.
use crate::{CancelToken, SshAuth, SshConfig, SshLink};
use anyhow::{bail, Result};
use std::time::Duration;
pub enum SessionSpec {
    Local(crate::local_pty_core::TerminalConfig),
    Ssh { config: SshConfig, sha256: String },
    ExplicitFixture(SshConfig),
}
pub fn fixture_mode() -> bool {
    std::env::var_os("OMNIPANEL_NATIVE_TEST_MODE").is_some_and(|v| v == "1")
}
pub async fn cancellation(token: &CancelToken) {
    while !token.is_cancelled() {
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
}
pub async fn connect_session(
    spec: SessionSpec,
    cols: u16,
    rows: u16,
    cancel: CancelToken,
) -> Result<SshLink> {
    if cancel.is_cancelled() {
        bail!("连接已取消");
    }
    let future = async {
        match spec {
            SessionSpec::Local(mut config) => {
                config.cols = cols;
                config.rows = rows;
                tokio::task::spawn_blocking(move || crate::spawn_local_pty(config)).await?
            }
            SessionSpec::Ssh { config, sha256 } => {
                crate::connect_verified_ssh(config, cols, rows, sha256).await
            }
            SessionSpec::ExplicitFixture(config) => {
                crate::connect_local_session(config, cols, rows).await
            }
        }
    };
    tokio::select! {
        biased;
        _ = cancellation(&cancel) => bail!("连接已取消"),
        result = tokio::time::timeout(Duration::from_secs(15), future) => {
            let link = result.map_err(|_| anyhow::anyhow!("连接超时"))??;
            if cancel.is_cancelled() { link.disconnect().await; bail!("连接已取消"); }
            Ok(link)
        }
    }
}
pub async fn probe_key(host: String, port: u16, cancel: CancelToken) -> Result<String> {
    tokio::select! {
        biased;
        _ = cancellation(&cancel) => bail!("主机密钥检查已取消"),
        result = tokio::time::timeout(Duration::from_secs(12), crate::probe_host_key(&host, port)) => {
            Ok(result.map_err(|_| anyhow::anyhow!("SSH握手超时"))?.map_err(|_| anyhow::anyhow!("SSH握手失败，未取得主机公钥"))?)
        }
    }
}
/// Single-line masked input can carry PEM pasted with spaces or literal \n.
/// Reconstruction never reads a path or discovers identities.
pub fn inline_key(input: &str) -> Result<String> {
    let input = input.replace("\\n", "\n");
    for kind in [
        "OPENSSH PRIVATE KEY",
        "RSA PRIVATE KEY",
        "EC PRIVATE KEY",
        "PRIVATE KEY",
        "ENCRYPTED PRIVATE KEY",
    ] {
        let begin = format!("-----BEGIN {kind}-----");
        let end = format!("-----END {kind}-----");
        if let Some(body) = input
            .trim()
            .strip_prefix(&begin)
            .and_then(|v| v.strip_suffix(&end))
        {
            let body: String = body.chars().filter(|c| !c.is_ascii_whitespace()).collect();
            if body.is_empty()
                || !body
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b"+/=".contains(&b))
            {
                bail!("私钥PEM格式无效");
            }
            let lines = body
                .as_bytes()
                .chunks(64)
                .map(|v| std::str::from_utf8(v).unwrap())
                .collect::<Vec<_>>()
                .join("\n");
            return Ok(format!("{begin}\n{lines}\n{end}\n"));
        }
    }
    bail!("需要显式PEM内容，不接受私钥路径/auto")
}
pub fn ssh_config(
    rec: &crate::ConnectionRecord,
    secret: String,
    passphrase: String,
) -> Result<SshConfig> {
    if rec.kind != crate::ConnectionKind::Ssh {
        bail!("不是通用SSH连接");
    }
    let auth = if rec.auth_key {
        SshAuth::PrivateKey {
            pem: Some(inline_key(&secret)?),
            key_path: None,
            key_id: None,
            passphrase: (!passphrase.is_empty()).then_some(passphrase),
        }
    } else {
        SshAuth::Password { password: secret }
    };
    Ok(SshConfig {
        host: rec.host.clone().unwrap_or_default(),
        port: rec.port.unwrap_or(22),
        user: rec.username.clone().unwrap_or_default(),
        auth,
        public_ip: None,
    })
}

/// Shared by normal GUI bootstrap and headless production-path checks.
/// This is the only mode-dependent server/database initialization entry.
pub async fn open_session_runtime(
    paths: crate::NativePaths,
    explicit_test: bool,
) -> Result<(crate::AppServices, crate::ConnectionStore)> {
    if explicit_test {
        let connections = crate::ConnectionStore::open(&paths)?;
        let mut services = crate::AppServices::open(paths)?;
        services.ensure_local_ssh_fixture().await?;
        Ok((services, connections))
    } else {
        let connections = crate::ConnectionStore::open_normal(&paths)?;
        Ok((crate::AppServices::open_normal(paths)?, connections))
    }
}
