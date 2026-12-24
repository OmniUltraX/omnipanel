//! Isolated local/SSH connection metadata. Metadata only — never passwords or official
//! `~/.omnipd` / official keyring material.

use anyhow::{anyhow, bail, Result};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::Path;

use crate::paths::NativePaths;

pub const LOCAL_SHELL_ID: &str = "local-shell";
pub const FIXTURE_SSH_ID: &str = "builtin-ssh-fixture";
pub const FIXTURE_SQLITE_ID: &str = "builtin-sqlite-fixture";
pub const GROUP_LOCAL: &str = "本地测试";
pub const CONNECTIONS_FORMAT: u32 = 1;

/// Only these hosts may be stored for a user-added SSH test connection.
pub fn is_allowed_loopback_host(host: &str) -> bool {
    let h = host.trim();
    matches!(h, "127.0.0.1" | "localhost" | "::1")
}

/// Resource-tree status for one connection. `this_connection_is_live` must
/// be derived only from sessions bound to *this* record, never from the
/// active tab of a different connection.
pub fn rail_connection_meta(rec: &ConnectionRecord, this_connection_is_live: bool) -> String {
    let status = if this_connection_is_live {
        "已连接"
    } else {
        "未连接"
    };
    if rec.kind == ConnectionKind::Local {
        return format!("本地PTY · {status}");
    }
    match rec.port {
        Some(p) => format!(
            "{}:{p} · {status}",
            rec.host.as_deref().unwrap_or("未知主机")
        ),
        None => format!("夹具 · {status}"),
    }
}

/// Only the in-process fixture may actually be logged into. Saving metadata
/// for port 22 (or any other non-fixture port) must not open a socket.
pub fn may_login_in_process_fixture(rec: &ConnectionRecord, fixture_port: u16) -> Result<()> {
    if rec.kind != ConnectionKind::SshLoopback {
        bail!("当前连接不是 loopback SSH");
    }
    let host = rec.host.as_deref().unwrap_or("");
    if !is_allowed_loopback_host(host) {
        bail!("本副本只允许登录 loopback 夹具");
    }
    if let Some(port) = rec.port {
        if port != fixture_port {
            bail!(
                "不会登录端口 {port}：本切片只会连接本进程夹具（端口 {fixture_port}）。已保存的是元数据，默认未连接。"
            );
        }
    }
    Ok(())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ConnectionKind {
    Local,
    Ssh,
    SshLoopback,
    SqliteFixture,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ConnectionRecord {
    pub id: String,
    pub name: String,
    pub group: String,
    pub kind: ConnectionKind,
    /// Present for SSH records. Loopback restriction applies only to test kind.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub host: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub port: Option<u16>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub username: Option<String>,
    #[serde(default)]
    pub builtin: bool,
    #[serde(default)]
    pub auth_key: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub host_key_sha256: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct ConnectionsFile {
    format: u32,
    connections: Vec<ConnectionRecord>,
}

#[derive(Debug, Clone)]
pub struct ConnectionStore {
    path: std::path::PathBuf,
    records: Vec<ConnectionRecord>,
    fixture_mode: bool,
}

impl ConnectionStore {
    pub fn open_normal(paths: &NativePaths) -> Result<Self> {
        let mut store = Self {
            path: paths.connections_path(),
            records: Self::normal_builtins(),
            fixture_mode: false,
        };
        store.reload()?;
        Ok(store)
    }
    fn normal_builtins() -> Vec<ConnectionRecord> {
        vec![ConnectionRecord {
            id: LOCAL_SHELL_ID.into(),
            name: "本地终端".into(),
            group: "本地".into(),
            kind: ConnectionKind::Local,
            host: None,
            port: None,
            username: None,
            builtin: true,
            auth_key: false,
            host_key_sha256: None,
        }]
    }
    pub fn add_ssh(
        &mut self,
        id: String,
        name: String,
        host: String,
        port: u16,
        username: String,
        auth_key: bool,
    ) -> Result<ConnectionRecord> {
        let rec = ConnectionRecord {
            id,
            name,
            group: "SSH".into(),
            kind: ConnectionKind::Ssh,
            host: Some(host),
            port: Some(port),
            username: Some(username),
            builtin: false,
            auth_key,
            host_key_sha256: None,
        };
        validate_record(&rec)?;
        if self.records.iter().any(|r| r.id == rec.id) {
            bail!("连接id重复");
        }
        self.records.push(rec.clone());
        self.persist()?;
        Ok(rec)
    }
    pub fn trust_host_key(&mut self, id: &str, sha256: String) -> Result<()> {
        if !sha256.starts_with("SHA256:") {
            bail!("无效的主机指纹");
        }
        let rec = self
            .records
            .iter_mut()
            .find(|r| r.id == id)
            .ok_or_else(|| anyhow!("连接不存在"))?;
        if let Some(old) = &rec.host_key_sha256 {
            if old != &sha256 {
                bail!("主机密钥已变化：拒绝覆盖已信任指纹");
            }
        }
        rec.host_key_sha256 = Some(sha256);
        self.persist()
    }

    pub fn builtins() -> Vec<ConnectionRecord> {
        vec![
            ConnectionRecord {
                id: FIXTURE_SSH_ID.into(),
                name: "本地 SSH 夹具".into(),
                group: GROUP_LOCAL.into(),
                kind: ConnectionKind::SshLoopback,
                host: Some("127.0.0.1".into()),
                port: None,
                username: Some("test".into()),
                builtin: true,
                auth_key: false,
                host_key_sha256: None,
            },
            ConnectionRecord {
                id: FIXTURE_SQLITE_ID.into(),
                name: "夹具 SQLite".into(),
                group: GROUP_LOCAL.into(),
                kind: ConnectionKind::SqliteFixture,
                host: None,
                port: None,
                username: None,
                builtin: true,
                auth_key: false,
                host_key_sha256: None,
            },
        ]
    }

    pub fn open(paths: &NativePaths) -> Result<Self> {
        Self::open_path(paths.connections_path())
    }

    pub fn builtins_only(path: impl AsRef<Path>) -> Self {
        Self {
            path: path.as_ref().to_path_buf(),
            records: Self::builtins(),
            fixture_mode: true,
        }
    }

    pub fn open_path(path: impl AsRef<Path>) -> Result<Self> {
        let path = path.as_ref().to_path_buf();
        let mut store = Self::builtins_only(&path);
        store.reload()?;
        Ok(store)
    }

    pub fn all(&self) -> &[ConnectionRecord] {
        &self.records
    }

    pub fn get(&self, id: &str) -> Option<&ConnectionRecord> {
        self.records.iter().find(|r| r.id == id)
    }

    /// Groups in insertion order, with builtin local tests first.
    pub fn groups(&self) -> Vec<(String, Vec<ConnectionRecord>)> {
        let mut out: Vec<(String, Vec<ConnectionRecord>)> = Vec::new();
        for rec in &self.records {
            if let Some((_, list)) = out.iter_mut().find(|(g, _)| g == &rec.group) {
                list.push(rec.clone());
            } else {
                out.push((rec.group.clone(), vec![rec.clone()]));
            }
        }
        out
    }

    pub fn reload(&mut self) -> Result<()> {
        let mut records = if self.fixture_mode {
            Self::builtins()
        } else {
            Self::normal_builtins()
        };
        if self.path.exists() {
            let raw = fs::read_to_string(&self.path)?;
            let file: ConnectionsFile = serde_json::from_str(&raw)
                .map_err(|e| anyhow!("connections.json 无法解析: {e}"))?;
            if file.format != CONNECTIONS_FORMAT {
                bail!(
                    "connections.json 格式 {} 不受支持（当前 {}）",
                    file.format,
                    CONNECTIONS_FORMAT
                );
            }
            for rec in file.connections {
                if rec.builtin {
                    continue;
                }
                validate_record(&rec)?;
                if !self.fixture_mode
                    && matches!(
                        rec.kind,
                        ConnectionKind::SshLoopback | ConnectionKind::SqliteFixture
                    )
                {
                    continue;
                }
                if records.iter().any(|e| e.id == rec.id) {
                    continue;
                }
                records.push(rec);
            }
        }
        self.records = records;
        Ok(())
    }

    pub fn add_ssh_loopback(
        &mut self,
        id: impl Into<String>,
        name: impl Into<String>,
        host: impl Into<String>,
        port: u16,
        username: impl Into<String>,
    ) -> Result<ConnectionRecord> {
        let rec = ConnectionRecord {
            id: id.into(),
            name: name.into(),
            group: GROUP_LOCAL.into(),
            kind: ConnectionKind::SshLoopback,
            host: Some(host.into()),
            port: Some(port),
            username: Some(username.into()),
            builtin: false,
            auth_key: false,
            host_key_sha256: None,
        };
        validate_record(&rec)?;
        if self.records.iter().any(|e| e.id == rec.id) {
            bail!("连接 id 已存在: {}", rec.id);
        }
        self.records.push(rec.clone());
        self.persist()?;
        Ok(rec)
    }

    pub fn remove(&mut self, id: &str) -> Result<()> {
        let Some(ix) = self.records.iter().position(|r| r.id == id) else {
            bail!("连接不存在: {id}");
        };
        if self.records[ix].builtin {
            bail!("不能删除内置连接");
        }
        self.records.remove(ix);
        self.persist()
    }

    pub fn persist(&self) -> Result<()> {
        if let Some(parent) = self.path.parent() {
            fs::create_dir_all(parent)?;
        }
        let file = ConnectionsFile {
            format: CONNECTIONS_FORMAT,
            connections: self
                .records
                .iter()
                .filter(|r| !r.builtin)
                .cloned()
                .collect(),
        };
        let json = serde_json::to_string_pretty(&file)?;
        if json.contains("password") || json.contains("secret") || json.contains("api_key") {
            bail!("拒绝写入疑似密钥字段的连接清单");
        }
        fs::write(&self.path, json)?;
        Ok(())
    }
}

fn validate_record(rec: &ConnectionRecord) -> Result<()> {
    if rec.id.trim().is_empty() || rec.name.trim().is_empty() {
        bail!("连接 id 和名称不能为空");
    }
    match rec.kind {
        ConnectionKind::Local => {
            if !rec.builtin {
                bail!("local shell uses native builtin");
            }
        }
        ConnectionKind::Ssh => {
            let h = rec.host.as_deref().unwrap_or("");
            let u = rec.username.as_deref().unwrap_or("");
            if h.trim().is_empty()
                || h.chars().any(|c| c.is_whitespace() || c.is_control())
                || u.trim().is_empty()
                || u.chars().any(char::is_control)
                || rec.port.unwrap_or(0) == 0
            {
                bail!("SSH主机、端口、用户无效");
            }
        }
        ConnectionKind::SshLoopback => {
            let host = rec.host.as_deref().unwrap_or("");
            if !is_allowed_loopback_host(host) {
                bail!(
                    "本副本只允许保存 loopback SSH 测试连接（127.0.0.1 / localhost / ::1），拒绝 {host}"
                );
            }
        }
        ConnectionKind::SqliteFixture => {
            if !rec.builtin {
                bail!("本切片不允许新增非夹具的数据库连接");
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn builtins_present_without_file() {
        let dir = tempdir().unwrap();
        let store = ConnectionStore::open_path(dir.path().join("connections.json")).unwrap();
        assert_eq!(store.all().len(), 2);
        assert!(store.get(FIXTURE_SSH_ID).unwrap().builtin);
        assert_eq!(store.groups().len(), 1);
    }

    #[test]
    fn persist_reload_loopback_without_password() {
        let dir = tempdir().unwrap();
        let path = dir.path().join("connections.json");
        let mut store = ConnectionStore::open_path(&path).unwrap();
        store
            .add_ssh_loopback("user-ssh-1", "本机测试 sshd", "127.0.0.1", 2222, "test")
            .unwrap();
        let raw = std::fs::read_to_string(&path).unwrap();
        assert!(!raw.contains("password"));
        assert!(!raw.contains("secret"));
        let reopened = ConnectionStore::open_path(&path).unwrap();
        assert_eq!(reopened.all().len(), 3);
        let rec = reopened.get("user-ssh-1").unwrap();
        assert_eq!(rec.port, Some(2222));
        assert!(!rec.builtin);
    }

    #[test]
    fn rejects_non_loopback() {
        let dir = tempdir().unwrap();
        let mut store = ConnectionStore::open_path(dir.path().join("c.json")).unwrap();
        let err = store
            .add_ssh_loopback("bad", "prod", "192.168.1.10", 22, "root")
            .unwrap_err();
        assert!(err.to_string().contains("loopback"));
    }

    #[test]
    fn cannot_remove_builtin() {
        let dir = tempdir().unwrap();
        let mut store = ConnectionStore::open_path(dir.path().join("c.json")).unwrap();
        assert!(store.remove(FIXTURE_SSH_ID).is_err());
    }

    #[test]
    fn add_loopback_is_metadata_only_and_shown_unconnected() {
        let dir = tempdir().unwrap();
        let mut store = ConnectionStore::open_path(dir.path().join("c.json")).unwrap();
        let rec = store
            .add_ssh_loopback("user-ssh-22", "本机 22", "127.0.0.1", 22, "test")
            .unwrap();
        let raw = std::fs::read_to_string(dir.path().join("c.json")).unwrap();
        assert!(!raw.contains("password"));
        // Adding must not be displayed as connected, even if the builtin fixture is live.
        assert_eq!(rail_connection_meta(&rec, false), "127.0.0.1:22 · 未连接");
        let fixture = store.get(FIXTURE_SSH_ID).unwrap();
        assert_eq!(rail_connection_meta(fixture, true), "夹具 · 已连接");
        // The new row still stays 未连接 when some *other* connection is live.
        assert_eq!(rail_connection_meta(&rec, false), "127.0.0.1:22 · 未连接");
        // Never allow login to port 22 when the in-process fixture is on another port.
        let err = may_login_in_process_fixture(&rec, 2345)
            .unwrap_err()
            .to_string();
        assert!(err.contains("不会登录端口 22"), "{err}");
        assert!(may_login_in_process_fixture(&rec, 22).is_ok());
    }
}
