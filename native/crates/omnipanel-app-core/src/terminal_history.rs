//! Official 0.8.58 terminal-history service, extracted into native-only storage.
//! Origin: crates/omnipanel-store/src/terminal_history.rs + storage.rs migration v22.
//! No production Storage bootstrap, config, keyring, database module or shell history import.
//!
//! 与 `ai_traces` 职责分离：本模块恢复用户可见时间线；ai_traces 为审计事件流。

use omnipanel_error::{ErrorCode, OmniError};
pub type HistoryError = OmniError;
use omnipanel_error::OmniResult;
use rusqlite::params;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::path::Path;

const DEFAULT_MAX_SESSIONS: u32 = 24;
const DEFAULT_MAX_BLOCKS: u32 = 200;
const MAX_OUTPUT_CHARS: usize = 8_000;
const MAX_AI_TEXT_CHARS: usize = 2_000;
const MAX_AI_THREAD_ITEMS: usize = 48;

/// 保留策略（由前端设置传入；非法值在此钳制）。
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TerminalHistoryRetainPolicy {
    pub max_sessions: u32,
    pub max_blocks_per_session: u32,
}

impl Default for TerminalHistoryRetainPolicy {
    fn default() -> Self {
        Self {
            max_sessions: DEFAULT_MAX_SESSIONS,
            max_blocks_per_session: DEFAULT_MAX_BLOCKS,
        }
    }
}

impl TerminalHistoryRetainPolicy {
    pub fn normalized(&self) -> Self {
        Self {
            max_sessions: self.max_sessions.clamp(1, 100),
            max_blocks_per_session: self.max_blocks_per_session.clamp(20, 500),
        }
    }
}

/// 持久化块记录（payload 为 JSON：output / reasoning / aiThread 等）。
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TerminalHistoryBlockRecord {
    pub id: String,
    pub session_id: String,
    pub kind: String,
    pub command: String,
    pub title: Option<String>,
    pub status: String,
    pub exit_code: Option<i32>,
    pub cwd: String,
    pub timestamp: i64,
    pub completed_at: Option<i64>,
    /// JSON 字符串：output、reasoning、aiThread、摘要及少量 UI 标志
    pub payload: String,
    pub updated_at: i64,
}

fn trim_head(text: &str, max: usize, label: &str) -> String {
    if text.len() <= max {
        return text.to_string();
    }
    // 按字符边界截断，避免切断 UTF-8
    let mut end = max;
    while end > 0 && !text.is_char_boundary(end) {
        end -= 1;
    }
    format!("{}…[{}]", &text[..end], label)
}

fn trim_tail(text: &str, max: usize, label: &str) -> String {
    if text.len() <= max {
        return text.to_string();
    }
    let mut start = text.len().saturating_sub(max);
    while start < text.len() && !text.is_char_boundary(start) {
        start += 1;
    }
    format!("…[{}]\n{}", label, &text[start..])
}

fn trim_ai_thread(value: &Value) -> Value {
    let Some(arr) = value.as_array() else {
        return value.clone();
    };
    let sliced = if arr.len() > MAX_AI_THREAD_ITEMS {
        &arr[arr.len() - MAX_AI_THREAD_ITEMS..]
    } else {
        arr.as_slice()
    };
    let items: Vec<Value> = sliced
        .iter()
        .map(|item| {
            let mut obj = match item.as_object() {
                Some(o) => o.clone(),
                None => return item.clone(),
            };
            let kind = obj
                .get("kind")
                .and_then(|v| v.as_str())
                .unwrap_or("message");
            if kind == "message" {
                if let Some(content) = obj.get("content").and_then(|v| v.as_str()) {
                    obj.insert(
                        "content".into(),
                        Value::String(trim_head(content, MAX_AI_TEXT_CHARS, "内容已截断")),
                    );
                }
                if let Some(reasoning) = obj.get("reasoning").and_then(|v| v.as_str()) {
                    obj.insert(
                        "reasoning".into(),
                        Value::String(trim_head(reasoning, MAX_AI_TEXT_CHARS, "推理已截断")),
                    );
                }
            } else {
                if let Some(args) = obj.get("args").and_then(|v| v.as_str()) {
                    obj.insert(
                        "args".into(),
                        Value::String(trim_head(args, MAX_AI_TEXT_CHARS, "参数已截断")),
                    );
                }
                if let Some(result) = obj.get("result").and_then(|v| v.as_str()) {
                    obj.insert(
                        "result".into(),
                        Value::String(trim_head(result, MAX_AI_TEXT_CHARS, "结果已截断")),
                    );
                }
            }
            Value::Object(obj)
        })
        .collect();
    Value::Array(items)
}

/// 写入前统一截断 payload，避免前后端两套 trim。
pub fn sanitize_payload_json(raw: &str) -> String {
    let mut value: Value = serde_json::from_str(raw).unwrap_or_else(|_| json!({}));
    let Some(obj) = value.as_object_mut() else {
        return "{}".to_string();
    };

    if let Some(output) = obj.get("output").and_then(|v| v.as_str()) {
        obj.insert(
            "output".into(),
            Value::String(trim_tail(output, MAX_OUTPUT_CHARS, "输出已截断")),
        );
    }
    if let Some(reasoning) = obj.get("reasoning").and_then(|v| v.as_str()) {
        obj.insert(
            "reasoning".into(),
            Value::String(trim_head(reasoning, MAX_AI_TEXT_CHARS, "推理已截断")),
        );
    }
    if let Some(summary) = obj.get("aiThreadSummary").and_then(|v| v.as_str()) {
        obj.insert(
            "aiThreadSummary".into(),
            Value::String(trim_head(summary, MAX_AI_TEXT_CHARS, "摘要已截断")),
        );
    }
    if let Some(thread) = obj.get("aiThread").cloned() {
        obj.insert("aiThread".into(), trim_ai_thread(&thread));
    }

    // 运行期字段不应落盘
    obj.remove("liveOutput");
    obj.remove("attachedListing");
    obj.remove("marker");

    serde_json::to_string(&value).unwrap_or_else(|_| "{}".to_string())
}

fn now_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

impl TerminalHistoryStore {
    pub fn terminal_history_upsert_blocks(
        &self,
        session_id: &str,
        workspace_id: Option<&str>,
        blocks: &[TerminalHistoryBlockRecord],
        policy: &TerminalHistoryRetainPolicy,
    ) -> OmniResult<()> {
        if session_id.is_empty() {
            return Ok(());
        }
        let policy = policy.normalized();
        let updated_at = now_ms();
        let conn = self.conn();
        let tx = conn.unchecked_transaction().map_err(map_sqlite)?;

        tx.execute(
            "INSERT INTO terminal_history_sessions (session_id, workspace_id, updated_at)
             VALUES (?1, ?2, ?3)
             ON CONFLICT(session_id) DO UPDATE SET
               workspace_id = COALESCE(excluded.workspace_id, terminal_history_sessions.workspace_id),
               updated_at = excluded.updated_at",
            params![session_id, workspace_id, updated_at],
        )
        .map_err(map_sqlite)?;

        for block in blocks {
            if block.id.is_empty() {
                continue;
            }
            let payload = sanitize_payload_json(&block.payload);
            let kind = if block.kind.is_empty() {
                "shell"
            } else {
                block.kind.as_str()
            };
            tx.execute(
                "INSERT INTO terminal_history_blocks (
                    id, session_id, kind, command, title, status, exit_code, cwd,
                    timestamp, completed_at, payload, updated_at
                 ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)
                 ON CONFLICT(id) DO UPDATE SET
                   session_id = excluded.session_id,
                   kind = excluded.kind,
                   command = excluded.command,
                   title = excluded.title,
                   status = excluded.status,
                   exit_code = excluded.exit_code,
                   cwd = excluded.cwd,
                   timestamp = excluded.timestamp,
                   completed_at = excluded.completed_at,
                   payload = excluded.payload,
                   updated_at = excluded.updated_at",
                params![
                    block.id,
                    session_id,
                    kind,
                    block.command,
                    block.title,
                    block.status,
                    block.exit_code,
                    block.cwd,
                    block.timestamp,
                    block.completed_at,
                    payload,
                    updated_at,
                ],
            )
            .map_err(map_sqlite)?;
        }

        // 会话内超限：删最旧块
        let max_blocks = policy.max_blocks_per_session as i64;
        tx.execute(
            "DELETE FROM terminal_history_blocks
             WHERE session_id = ?1
               AND id NOT IN (
                 SELECT id FROM terminal_history_blocks
                 WHERE session_id = ?1
                 ORDER BY timestamp DESC, updated_at DESC
                 LIMIT ?2
               )",
            params![session_id, max_blocks],
        )
        .map_err(map_sqlite)?;

        // 全局会话超限：删最旧会话（CASCADE 删块）
        let max_sessions = policy.max_sessions as i64;
        tx.execute(
            "DELETE FROM terminal_history_sessions
             WHERE session_id NOT IN (
               SELECT session_id FROM terminal_history_sessions
               ORDER BY updated_at DESC
               LIMIT ?1
             )",
            params![max_sessions],
        )
        .map_err(map_sqlite)?;

        tx.commit().map_err(map_sqlite)?;
        Ok(())
    }

    pub fn terminal_history_load_session(
        &self,
        session_id: &str,
    ) -> OmniResult<Vec<TerminalHistoryBlockRecord>> {
        let mut stmt = self
            .conn()
            .prepare(
                "SELECT id, session_id, kind, command, title, status, exit_code, cwd,
                        timestamp, completed_at, payload, updated_at
                 FROM terminal_history_blocks
                 WHERE session_id = ?1
                 ORDER BY timestamp ASC, updated_at ASC",
            )
            .map_err(map_sqlite)?;
        let rows = stmt
            .query_map([session_id], |row| {
                Ok(TerminalHistoryBlockRecord {
                    id: row.get(0)?,
                    session_id: row.get(1)?,
                    kind: row.get(2)?,
                    command: row.get(3)?,
                    title: row.get(4)?,
                    status: row.get(5)?,
                    exit_code: row.get(6)?,
                    cwd: row.get(7)?,
                    timestamp: row.get(8)?,
                    completed_at: row.get(9)?,
                    payload: row.get(10)?,
                    updated_at: row.get(11)?,
                })
            })
            .map_err(map_sqlite)?;
        let mut out = Vec::new();
        for row in rows {
            out.push(row.map_err(map_sqlite)?);
        }
        Ok(out)
    }

    pub fn terminal_history_remove_block(
        &self,
        session_id: &str,
        block_id: &str,
    ) -> OmniResult<()> {
        self.conn()
            .execute(
                "DELETE FROM terminal_history_blocks WHERE id = ?1 AND session_id = ?2",
                params![block_id, session_id],
            )
            .map_err(map_sqlite)?;
        Ok(())
    }

    pub fn terminal_history_clear_session(&self, session_id: &str) -> OmniResult<()> {
        // CASCADE 会删块；显式删 session 行
        self.conn()
            .execute(
                "DELETE FROM terminal_history_sessions WHERE session_id = ?1",
                params![session_id],
            )
            .map_err(map_sqlite)?;
        Ok(())
    }

    pub fn terminal_history_clear_all(&self) -> OmniResult<()> {
        let conn = self.conn();
        let tx = conn.unchecked_transaction().map_err(map_sqlite)?;
        tx.execute("DELETE FROM terminal_history_blocks", [])
            .map_err(map_sqlite)?;
        tx.execute("DELETE FROM terminal_history_sessions", [])
            .map_err(map_sqlite)?;
        tx.commit().map_err(map_sqlite)?;
        Ok(())
    }

    pub fn terminal_history_counts(&self) -> OmniResult<(u32, u32)> {
        let sessions: i64 = self
            .conn()
            .query_row(
                "SELECT COUNT(*) FROM terminal_history_sessions",
                [],
                |row| row.get(0),
            )
            .map_err(map_sqlite)?;
        let blocks: i64 = self
            .conn()
            .query_row("SELECT COUNT(*) FROM terminal_history_blocks", [], |row| {
                row.get(0)
            })
            .map_err(map_sqlite)?;
        Ok((sessions.max(0) as u32, blocks.max(0) as u32))
    }

    pub fn terminal_history_prune(&self, policy: &TerminalHistoryRetainPolicy) -> OmniResult<()> {
        let policy = policy.normalized();
        let conn = self.conn();
        let tx = conn.unchecked_transaction().map_err(map_sqlite)?;
        let max_sessions = policy.max_sessions as i64;
        let max_blocks = policy.max_blocks_per_session as i64;

        tx.execute(
            "DELETE FROM terminal_history_sessions
             WHERE session_id NOT IN (
               SELECT session_id FROM terminal_history_sessions
               ORDER BY updated_at DESC
               LIMIT ?1
             )",
            params![max_sessions],
        )
        .map_err(map_sqlite)?;

        // 每个会话裁块：用子查询按 session 处理
        let session_ids: Vec<String> = {
            let mut stmt = tx
                .prepare("SELECT session_id FROM terminal_history_sessions")
                .map_err(map_sqlite)?;
            let rows = stmt.query_map([], |row| row.get(0)).map_err(map_sqlite)?;
            let mut ids = Vec::new();
            for row in rows {
                ids.push(row.map_err(map_sqlite)?);
            }
            ids
        };

        for sid in session_ids {
            tx.execute(
                "DELETE FROM terminal_history_blocks
                 WHERE session_id = ?1
                   AND id NOT IN (
                     SELECT id FROM terminal_history_blocks
                     WHERE session_id = ?1
                     ORDER BY timestamp DESC, updated_at DESC
                     LIMIT ?2
                   )",
                params![sid, max_blocks],
            )
            .map_err(map_sqlite)?;
        }

        tx.commit().map_err(map_sqlite)?;
        Ok(())
    }
}

/// Dedicated command-history database. The rest of the database module remains deferred.
pub struct TerminalHistoryStore {
    conn: rusqlite::Connection,
}
fn map_sqlite(err: rusqlite::Error) -> OmniError {
    OmniError::new(ErrorCode::Storage, "终端历史存储失败").with_cause(err.to_string())
}
impl TerminalHistoryStore {
    pub fn open(path: &Path) -> anyhow::Result<Self> {
        // Precreate mode 0600; no password, output, PEM or shell dotfile is read.
        let mut options = std::fs::OpenOptions::new();
        options.create(true).write(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options.mode(0o600);
        }
        let file = options.open(path)?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            file.set_permissions(std::fs::Permissions::from_mode(0o600))?;
        }
        drop(file);
        Self::init(rusqlite::Connection::open(path)?)
    }
    #[cfg(test)]
    fn open_in_memory() -> anyhow::Result<Self> {
        Self::init(rusqlite::Connection::open_in_memory()?)
    }
    fn init(conn: rusqlite::Connection) -> anyhow::Result<Self> {
        conn.busy_timeout(std::time::Duration::from_millis(250))?;
        conn.execute_batch(
            "PRAGMA foreign_keys=ON; PRAGMA journal_mode=DELETE; PRAGMA secure_delete=ON;",
        )?;
        conn.execute_batch(r#"    CREATE TABLE IF NOT EXISTS terminal_history_sessions (
        session_id   TEXT PRIMARY KEY,
        workspace_id TEXT,
        updated_at   INTEGER NOT NULL
    );
    CREATE TABLE IF NOT EXISTS terminal_history_blocks (
        id           TEXT PRIMARY KEY,
        session_id   TEXT NOT NULL REFERENCES terminal_history_sessions(session_id) ON DELETE CASCADE,
        kind         TEXT NOT NULL DEFAULT 'shell',
        command      TEXT NOT NULL DEFAULT '',
        title        TEXT,
        status       TEXT NOT NULL,
        exit_code    INTEGER,
        cwd          TEXT NOT NULL DEFAULT '',
        timestamp    INTEGER NOT NULL,
        completed_at INTEGER,
        payload      TEXT NOT NULL DEFAULT '{}',
        updated_at   INTEGER NOT NULL
    );
    CREATE INDEX IF NOT EXISTS idx_term_hist_blocks_session_ts
        ON terminal_history_blocks(session_id, timestamp);
    CREATE INDEX IF NOT EXISTS idx_term_hist_sessions_updated
        ON terminal_history_sessions(updated_at);"#)?;
        Ok(Self { conn })
    }
    fn conn(&self) -> &rusqlite::Connection {
        &self.conn
    }
    /// Native adapter: enumerate prior sessions only within the selected connection.
    /// workspace_id is namespaced `native-connection:<id>` (not an imported old workspace).
    pub fn native_sessions(&self, connection: &str) -> OmniResult<Vec<(String, u32)>> {
        let scope = format!("native-connection:{connection}");
        let mut stmt=self.conn.prepare("SELECT s.session_id,COUNT(b.id) FROM terminal_history_sessions s LEFT JOIN terminal_history_blocks b ON b.session_id=s.session_id WHERE s.workspace_id=?1 GROUP BY s.session_id ORDER BY s.updated_at DESC,s.session_id DESC").map_err(map_sqlite)?;
        stmt.query_map([scope], |r| Ok((r.get(0)?, r.get(1)?)))
            .map_err(map_sqlite)?
            .map(|x| x.map_err(map_sqlite))
            .collect()
    }
    pub fn record_submitted(&self, session:&str, connection:&str, command:&str, cwd:&str) -> OmniResult<bool> {
        self.record_submitted_id(session,connection,command,cwd).map(|id|id.is_some())
    }
    pub fn record_submitted_id(
        &self,
        session: &str,
        connection: &str,
        command: &str,
        cwd: &str,
    ) -> OmniResult<Option<String>> {
        if !safe_history_command(command) {
            return Ok(None);
        }
        let stamp = now_ms();
        let block = TerminalHistoryBlockRecord {
            id: unique_history_id("command"),
            session_id: session.into(),
            kind: "shell".into(),
            command: command.trim().into(),
            title: None,
            status: "submitted".into(),
            exit_code: None,
            cwd: cwd.into(),
            timestamp: stamp,
            completed_at: None,
            payload: "{}".into(),
            updated_at: stamp,
        };
        let id = block.id.clone();
        self.terminal_history_upsert_blocks(
            session,
            Some(&format!("native-connection:{connection}")),
            &[block],
            &TerminalHistoryRetainPolicy::default(),
        )?;
        Ok(Some(id))
    }
    /// Completion is attached to the exact row created by this live session.
    /// Caller must supply an actual OSC133D exit, never timeout/inferred success.
    pub fn complete_submitted(&self,session:&str,id:&str,exit:i32)->OmniResult<bool>{
        let now=now_ms();
        let count=self.conn.execute("UPDATE terminal_history_blocks SET status='completed',exit_code=?1,completed_at=?2,updated_at=?2 WHERE session_id=?3 AND id=?4 AND status='submitted'",rusqlite::params![exit,now,session,id]).map_err(map_sqlite)?;
        Ok(count==1)
    }

}
/// Caller must FIRST establish trusted idle and a successful PTY command write.
/// This rejects comments/internal history, leading-space opt-out and credential-shaped values.
/// It cannot infer every possible shell secret: never type secrets as literal shell commands.
pub fn safe_history_command(command: &str) -> bool {
    if command.starts_with(char::is_whitespace) {
        return false;
    }
    let command = command.trim();
    let lower = command.to_lowercase();
    !command.is_empty()
        && command.len() <= 8192
        && !command.starts_with('#')
        && !command.chars().any(|c| c.is_control())
        && !lower.contains("-----begin")
        && ![
            "password=",
            "passwd=",
            "passphrase=",
            "token=",
            "secret=",
            "authorization:",
            "sshpass ",
        ]
        .iter()
        .any(|x| lower.contains(x))
        && !matches!(
            command.split_whitespace().next(),
            Some("history" | "__omnipanel_history")
        )
}
pub fn main_history_session(connection: &str) -> String {
    format!("native:{connection}:main")
}
pub fn unique_history_id(prefix: &str) -> String {
    static SEQ: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
    format!(
        "{prefix}:{}:{}:{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos(),
        SEQ.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
    )
}
/// Unique directory/temporary-file component; history IDs themselves remain unchanged.
pub fn unique_filename_id(prefix: &str) -> String {
    unique_history_id(prefix).chars().map(|c| {
        if c.is_ascii_alphanumeric() || c == '-' || c == '_' { c } else { '-' }
    }).collect()
}
#[cfg(test)]
mod filename_id_tests {
    #[test]
    fn unique_components_are_windows_safe_without_changing_history_ids() {
        let id=super::unique_filename_id("provider-check");
        assert!(id.chars().all(|c| c.is_ascii_alphanumeric() || c=='-' || c=='_'), "Windows file component is invalid: {id}");
        assert_ne!(id,super::unique_filename_id("provider-check"));
        assert!(super::unique_history_id("command").starts_with("command:"));
    }
}
/// Port of commandHistoryIndex.ts: newest command wins, case-insensitive dedup;
/// no query =>50, fuzzy query =>100. No unsafe shell-dotfile or AI draft import.
pub fn command_history_index(
    records: &[TerminalHistoryBlockRecord],
    query: &str,
) -> Vec<TerminalHistoryBlockRecord> {
    let mut seen = std::collections::HashSet::new();
    let mut rows: Vec<_> = records
        .iter()
        .rev()
        .filter(|r| {
            r.kind == "shell"
                && safe_history_command(&r.command)
                && seen.insert(r.command.trim().to_lowercase())
        })
        .cloned()
        .collect();
    if !query.trim().is_empty() {
        rows.retain(|r| history_fuzzy_score(query, &r.command) > 0);
        rows.sort_by_key(|r| {
            std::cmp::Reverse((history_fuzzy_score(query, &r.command), r.timestamp))
        });
    }
    rows.truncate(if query.trim().is_empty() { 50 } else { 100 });
    rows
}
/// Port of fuzzyMatch.ts scoring (Unicode scalar iteration instead of JS UTF16).
pub fn history_fuzzy_score(query: &str, target: &str) -> i32 {
    fn subseq(q: &[char], t: &[char]) -> i32 {
        if q.is_empty() || t.is_empty() {
            return 0;
        }
        let (mut qi, mut score, mut prev) = (0, 0, None);
        for (ti, ch) in t.iter().enumerate() {
            if qi < q.len() && *ch == q[qi] {
                score += 10;
                if prev == ti.checked_sub(1) && ti > 0 {
                    score += 6
                }
                if ti == 0 {
                    score += 4
                }
                prev = Some(ti);
                qi += 1;
            }
        }
        if qi == q.len() {
            score
        } else {
            0
        }
    }
    let q: Vec<char> = query.trim().to_lowercase().chars().collect();
    if q.is_empty() {
        return 1;
    }
    let lower = target.to_lowercase();
    let t: Vec<char> = lower.chars().collect();
    let collapsed: Vec<char> = t
        .iter()
        .copied()
        .filter(|c| !c.is_whitespace() && !matches!(c, '/' | '\\' | '_' | '.' | '-'))
        .collect();
    let initials: Vec<char> = lower
        .split(|c: char| c.is_whitespace() || matches!(c, '/' | '\\'))
        .filter_map(|p| p.chars().next())
        .collect();
    let mut loose = 0;
    if initials.first() == q.first() {
        let (mut qi, mut ti, mut skips) = (0, 0, 0);
        while qi < q.len() && ti < initials.len() {
            if q[qi] == initials[ti] {
                qi += 1;
                ti += 1;
            } else if skips < 1 {
                qi += 1;
                skips += 1;
            } else {
                ti += 1;
            }
        }
        while qi < q.len() && skips < 1 {
            qi += 1;
            skips += 1;
        }
        if qi == q.len() {
            loose = 10 * q.len() as i32 - skips * 3;
        }
    }
    let mut score = [
        subseq(&q, &t),
        subseq(&q, &collapsed),
        subseq(&q, &initials),
        loose,
    ]
    .into_iter()
    .max()
    .unwrap_or(0);
    if score > 0 && lower.starts_with(query.trim().to_lowercase().as_str()) {
        score += 100
    }
    score
}
/// Port of useCommandHistoryBrowse.ts; selection never submits a command.
#[derive(Default, Debug)]
pub struct CommandHistoryBrowse {
    pub index: Option<usize>,
    pub draft: String,
    pub selected_value: Option<String>,
}
impl CommandHistoryBrowse {
    pub fn reset(&mut self) {
        *self = Self::default()
    }
    pub fn edit(&mut self, value: &str) {
        if self.selected_value.as_deref() != Some(value) {
            self.reset();
        }
    }
    pub fn up(&mut self, items: &[String], current: &str) -> Option<String> {
        if items.is_empty() {
            return None;
        }
        let index = match self.index {
            Some(i) => (i + 1).min(items.len() - 1),
            None => {
                self.draft = current.into();
                0
            }
        };
        self.index = Some(index);
        self.selected_value = Some(items[index].clone());
        self.selected_value.clone()
    }
    pub fn down(&mut self, items: &[String]) -> Option<String> {
        let i = self.index?;
        if i == 0 {
            let draft = self.draft.clone();
            self.reset();
            return Some(draft);
        }
        let index = (i - 1).min(items.len().saturating_sub(1));
        let value = items.get(index)?.clone();
        self.index = Some(index);
        self.selected_value = Some(value.clone());
        Some(value)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_block(id: &str, session: &str, ts: i64, output: &str) -> TerminalHistoryBlockRecord {
        TerminalHistoryBlockRecord {
            id: id.into(),
            session_id: session.into(),
            kind: "shell".into(),
            command: "echo hi".into(),
            title: None,
            status: "completed".into(),
            exit_code: Some(0),
            cwd: "/tmp".into(),
            timestamp: ts,
            completed_at: Some(ts),
            payload: json!({ "output": output }).to_string(),
            updated_at: ts,
        }
    }

    #[test]
    fn upsert_load_and_prune_blocks() {
        let storage = TerminalHistoryStore::open_in_memory().unwrap();
        let policy = TerminalHistoryRetainPolicy {
            max_sessions: 2,
            max_blocks_per_session: 20,
        };

        storage
            .terminal_history_upsert_blocks(
                "s1",
                None,
                &[
                    sample_block("b1", "s1", 100, "out1"),
                    sample_block("b2", "s1", 200, "out2"),
                ],
                &policy,
            )
            .unwrap();

        let loaded = storage.terminal_history_load_session("s1").unwrap();
        assert_eq!(loaded.len(), 2);
        assert_eq!(loaded[0].id, "b1");
        assert!(loaded[0].payload.contains("out1"));

        // 超限会话淘汰
        storage
            .terminal_history_upsert_blocks(
                "s2",
                None,
                &[sample_block("c1", "s2", 300, "x")],
                &policy,
            )
            .unwrap();
        storage
            .terminal_history_upsert_blocks(
                "s3",
                None,
                &[sample_block("d1", "s3", 400, "y")],
                &policy,
            )
            .unwrap();

        let (sessions, _) = storage.terminal_history_counts().unwrap();
        assert_eq!(sessions, 2);
        assert!(storage
            .terminal_history_load_session("s1")
            .unwrap()
            .is_empty());
    }

    #[test]
    fn sanitize_truncates_long_output() {
        let long = "a".repeat(20_000);
        let raw =
            json!({ "output": long, "liveOutput": { "x": 1 }, "attachedListing": [] }).to_string();
        let cleaned = sanitize_payload_json(&raw);
        let v: Value = serde_json::from_str(&cleaned).unwrap();
        let out = v["output"].as_str().unwrap();
        assert!(out.len() < 20_000);
        assert!(out.contains("输出已截断"));
        assert!(v.get("liveOutput").is_none());
        assert!(v.get("attachedListing").is_none());
    }

    #[test]
    fn remove_and_clear() {
        let storage = TerminalHistoryStore::open_in_memory().unwrap();
        let policy = TerminalHistoryRetainPolicy::default();
        storage
            .terminal_history_upsert_blocks(
                "s1",
                None,
                &[
                    sample_block("b1", "s1", 1, "a"),
                    sample_block("b2", "s1", 2, "b"),
                ],
                &policy,
            )
            .unwrap();
        storage.terminal_history_remove_block("s1", "b1").unwrap();
        assert_eq!(
            storage.terminal_history_load_session("s1").unwrap().len(),
            1
        );
        storage.terminal_history_clear_session("s1").unwrap();
        assert!(storage
            .terminal_history_load_session("s1")
            .unwrap()
            .is_empty());
    }
}

#[cfg(test)]
mod native_history_tests {
    use super::*;
    #[test]
    fn real_sqlite_restart_scopes_delete_clear_and_safe_command_boundary() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("terminal-history.sqlite3");
        let a = main_history_session("local-shell");
        let b = unique_history_id("local-tab");
        let remote = main_history_session("synthetic-ssh");
        {
            let store = TerminalHistoryStore::open(&path).unwrap();
            for command in [
                "echo FIRST-HISTORY",
                r"printf '中文\n'",
                "cd /dev/prod/module",
            ] {
                assert!(store
                    .record_submitted(&a, "local-shell", command, "/synthetic")
                    .unwrap());
            }
            for command in [
                " # draft",
                "# unapproved NL",
                " password=synthetic",
                "export PASSWORD=synthetic",
                "-----BEGIN PRIVATE KEY-----",
                "history",
                "",
                "echo x\nsecret",
            ] {
                assert!(!store
                    .record_submitted(&a, "local-shell", command, "/")
                    .unwrap());
            }
            store
                .record_submitted(&b, "local-shell", "echo SECOND-TAB", "/")
                .unwrap();
            store
                .record_submitted(&remote, "synthetic-ssh", "echo REMOTE", "/")
                .unwrap();
            assert_eq!(store.terminal_history_counts().unwrap(), (3, 5));
        }
        let store = TerminalHistoryStore::open(&path).unwrap();
        let rows = store.terminal_history_load_session(&a).unwrap();
        assert_eq!(rows.len(), 3);
        assert!(rows
            .iter()
            .all(|x| x.payload == "{}" && x.status == "submitted"));
        assert_eq!(store.native_sessions("local-shell").unwrap().len(), 2);
        assert_eq!(store.native_sessions("synthetic-ssh").unwrap().len(), 1);
        // Wrong session cannot delete a different tab's block.
        store
            .terminal_history_remove_block(&b, &rows[0].id)
            .unwrap();
        assert_eq!(store.terminal_history_load_session(&a).unwrap().len(), 3);
        store
            .terminal_history_remove_block(&a, &rows[0].id)
            .unwrap();
        assert_eq!(store.terminal_history_load_session(&a).unwrap().len(), 2);
        store.terminal_history_clear_session(&a).unwrap();
        assert_eq!(store.terminal_history_counts().unwrap(), (2, 2));
        assert_eq!(store.terminal_history_load_session(&b).unwrap().len(), 1);
        store.terminal_history_clear_all().unwrap();
        assert_eq!(store.terminal_history_counts().unwrap(), (0, 0));
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            assert_eq!(
                std::fs::metadata(path).unwrap().permissions().mode() & 0o777,
                0o600
            );
        }
    }
    #[test]
    fn browse_preserves_draft_and_fuzzy_paths_match_official_rank_rules() {
        let items = vec!["echo newest".into(), "echo oldest".into()];
        let mut b = CommandHistoryBrowse::default();
        assert_eq!(b.up(&items, "draft").unwrap(), "echo newest");
        b.edit("echo newest");
        assert_eq!(b.up(&items, "").unwrap(), "echo oldest");
        assert_eq!(b.up(&items, "").unwrap(), "echo oldest");
        assert_eq!(b.down(&items).unwrap(), "echo newest");
        assert_eq!(b.down(&items).unwrap(), "draft");
        assert!(b.down(&items).is_none());
        b.up(&items, "original");
        b.edit("manual edit");
        assert!(b.index.is_none());
        assert!(history_fuzzy_score("cdpm", "cd /dev/prod/module") > 0);
        assert!(history_fuzzy_score("a", "apps") > history_fuzzy_score("a", "cloudcanal"));
        assert_eq!(history_fuzzy_score("zzq", "echo foo"), 0);
        assert!(history_fuzzy_score("中文", "printf 中文") > 0);
    }
}
