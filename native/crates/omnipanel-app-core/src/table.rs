use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use anyhow::{bail, Context, Result};
use omnipanel_db::{
    wrap_select_with_limit as official_wrap_select_with_limit, DbDriver, DbParams,
    QueryResult as OfficialQueryResult, SqliteDriver,
};
use omnipanel_error::OmniError;
use rusqlite::{params, Connection, OpenFlags, OptionalExtension};
use serde_json::Value;

const DEFAULT_TOTAL: u32 = 100_000;

#[derive(Debug, Clone, Copy)]
pub struct PageQuery {
    pub limit: u32,
    pub offset: u32,
}

impl PageQuery {
    pub fn sanitize(self) -> Self {
        let limit = self.limit.clamp(1, 500);
        Self {
            limit,
            offset: self.offset,
        }
    }
}

#[derive(Debug, Clone)]
pub struct PageRow {
    pub id: i64,
    pub name: String,
    pub value: i64,
    pub group_name: String,
}

#[derive(Debug, Clone)]
pub struct TablePage {
    pub total: u32,
    pub limit: u32,
    pub offset: u32,
    pub rows: Vec<PageRow>,
}

#[derive(Debug, Clone)]
pub struct CancelToken {
    flag: Arc<AtomicBool>,
}

impl CancelToken {
    pub fn new() -> Self {
        Self {
            flag: Arc::new(AtomicBool::new(false)),
        }
    }

    pub fn cancel(&self) {
        self.flag.store(true, Ordering::SeqCst);
    }

    pub fn reset(&self) {
        self.flag.store(false, Ordering::SeqCst);
    }

    pub fn is_cancelled(&self) -> bool {
        self.flag.load(Ordering::SeqCst)
    }
}

pub struct TableService {
    path: std::path::PathBuf,
    driver: SqliteDriver,
    cancel: CancelToken,
    total: u32,
}

impl TableService {
    pub fn open_and_seed(path: &Path, total: u32) -> Result<Self> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let conn = Connection::open_with_flags(
            path,
            OpenFlags::SQLITE_OPEN_READ_WRITE
                | OpenFlags::SQLITE_OPEN_CREATE
                | OpenFlags::SQLITE_OPEN_NO_MUTEX,
        )
        .with_context(|| format!("open {}", path.display()))?;
        conn.execute_batch(
            "PRAGMA journal_mode=WAL;
             PRAGMA synchronous=NORMAL;
             CREATE TABLE IF NOT EXISTS items (
                 id INTEGER PRIMARY KEY,
                 name TEXT NOT NULL,
                 value INTEGER NOT NULL,
                 group_name TEXT NOT NULL
             );",
        )?;
        let existing: Option<i64> = conn
            .query_row("SELECT COUNT(*) FROM items", [], |r| r.get(0))
            .optional()?;
        let existing = existing.unwrap_or(0) as u32;
        if existing != total {
            seed_fixture_db_on(&conn, total)?;
        }
        seed_meta_table(&conn)?;
        // Drop the seeding connection before the official driver opens its own.
        drop(conn);
        let driver = run_async(SqliteDriver::connect(&sqlite_params(path)))
            .map_err(map_db_err)
            .with_context(|| format!("SqliteDriver connect {}", path.display()))?;
        Ok(Self {
            path: path.to_path_buf(),
            driver,
            cancel: CancelToken::new(),
            total,
        })
    }

    pub fn total(&self) -> u32 {
        self.total
    }

    pub fn cancel_token(&self) -> CancelToken {
        self.cancel.clone()
    }

    pub fn driver_backend(&self) -> &'static str {
        "omnipanel-db-sqlite (extracted official 0.8.58 SqliteDriver)"
    }

    pub fn fixture_path(&self) -> &Path {
        &self.path
    }

    /// 后端分页：只把当前页行返回给 UI，绝不把 10 万行一次性读出。
    /// 走官方 `SqliteDriver::preview` / `count`（items 表）。
    pub fn query(&self, query: PageQuery) -> Result<TablePage> {
        if self.cancel.is_cancelled() {
            bail!("query cancelled / 查询已取消");
        }
        let page = self.preview("items", query)?;
        let rows = page
            .rows
            .into_iter()
            .map(page_row_from_cells)
            .collect::<Result<Vec<_>>>()?;
        Ok(TablePage {
            total: page.total.unwrap_or(self.total as u64) as u32,
            limit: query.sanitize().limit,
            offset: query.sanitize().offset,
            rows,
        })
    }

    pub fn list_tables(&self) -> Result<Vec<String>> {
        if self.cancel.is_cancelled() {
            bail!("query cancelled / 查询已取消");
        }
        run_async(self.driver.list_tables()).map_err(map_db_err)
    }

    /// 预览表：真正调用官方 `DbDriver::preview` + `count`（LIMIT/OFFSET，后端分页）。
    pub fn preview(&self, table: &str, query: PageQuery) -> Result<QueryResult> {
        if self.cancel.is_cancelled() {
            bail!("query cancelled / 查询已取消");
        }
        let _ident = quote_ident(table)?;
        let q = query.sanitize();
        let official =
            run_async(
                self.driver
                    .preview(table, q.limit as i64, q.offset as i64, None, None),
            )
            .map_err(map_db_err)?;
        if self.cancel.is_cancelled() {
            bail!("query cancelled / 查询已取消");
        }
        let total = run_async(self.driver.count(table, None)).map_err(map_db_err)?;
        Ok(facade_query_result(official, Some(total as u64)))
    }

    /// 只读 SELECT/WITH。写操作与多语句一律在调用 driver 之前拒绝。
    /// 包装使用提取的官方 `wrap_select_with_limit`；若官方因已有 LIMIT 而跳过包裹，
    /// 本适配层仍会再套一层页大小上限，避免一次拉出十万行。取消标记仍会检查。
    pub fn execute_readonly(&self, sql: &str, query: PageQuery) -> Result<QueryResult> {
        if self.cancel.is_cancelled() {
            bail!("query cancelled / 查询已取消");
        }
        let body = assert_readonly_select(sql)?;
        let q = query.sanitize();
        let wrapped = wrap_select_with_page_cap(body, q.limit as i64, q.offset as i64);
        let official = run_async(self.driver.execute(&wrapped)).map_err(map_db_err)?;
        if self.cancel.is_cancelled() {
            bail!("query cancelled / 查询已取消");
        }
        let count_sql = format!("SELECT COUNT(*) AS count FROM ({body}) AS __omnipanel_count__");
        let total = run_async(self.driver.execute(&count_sql))
            .ok()
            .and_then(|r| r.rows.first()?.first().cloned())
            .and_then(json_to_u64);
        Ok(facade_query_result(official, total))
    }
}

/// 对齐 `omnipanel-db::QueryResult` 的列/行/影响行数形状（本切片单元格为字符串）。
/// 官方类型用 `serde_json::Value`；门面在适配层把单元格转成字符串，并附带分页 `total`。
#[derive(Debug, Clone)]
pub struct QueryResult {
    pub columns: Vec<String>,
    pub rows: Vec<Vec<String>>,
    pub rows_affected: u64,
    /// 可分页查询时的总行数；自定义 SELECT 计数失败时为 None。
    pub total: Option<u64>,
}

fn sqlite_params(path: &Path) -> DbParams {
    DbParams {
        db_type: "sqlite".into(),
        host: String::new(),
        port: 0,
        user: String::new(),
        password: String::new(),
        database: path.to_string_lossy().into_owned(),
        ssl: false,
        sid: String::new(),
        sysdba: false,
    }
}

fn map_db_err(err: OmniError) -> anyhow::Error {
    anyhow::anyhow!(err)
}

fn run_async<F, T>(fut: F) -> T
where
    F: std::future::Future<Output = T> + Send,
    T: Send,
{
    match tokio::runtime::Handle::try_current() {
        Ok(handle) => {
            if handle.runtime_flavor() == tokio::runtime::RuntimeFlavor::CurrentThread {
                std::thread::scope(|scope| {
                    scope
                        .spawn(|| {
                            tokio::runtime::Builder::new_current_thread()
                                .enable_all()
                                .build()
                                .expect("driver runtime")
                                .block_on(fut)
                        })
                        .join()
                        .expect("driver worker")
                })
            } else {
                tokio::task::block_in_place(|| handle.block_on(fut))
            }
        }
        Err(_) => tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .expect("driver runtime")
            .block_on(fut),
    }
}

fn facade_query_result(official: OfficialQueryResult, total: Option<u64>) -> QueryResult {
    QueryResult {
        columns: official.columns,
        rows: official
            .rows
            .into_iter()
            .map(|row| row.into_iter().map(json_to_cell).collect())
            .collect(),
        rows_affected: official.rows_affected,
        total,
    }
}

fn json_to_cell(value: Value) -> String {
    match value {
        Value::Null => String::new(),
        Value::Bool(v) => v.to_string(),
        Value::Number(n) => n.to_string(),
        Value::String(s) => s,
        Value::Array(_) | Value::Object(_) => {
            if value.get("__omni").and_then(|v| v.as_str()) == Some("blob") {
                let size = value.get("size").and_then(|v| v.as_u64()).unwrap_or(0);
                format!("<blob {size} bytes>")
            } else {
                value.to_string()
            }
        }
    }
}

fn json_to_u64(value: Value) -> Option<u64> {
    match value {
        Value::Number(n) => n.as_u64().or_else(|| n.as_i64().map(|v| v.max(0) as u64)),
        Value::String(s) => s.parse().ok(),
        _ => None,
    }
}

fn page_row_from_cells(cells: Vec<String>) -> Result<PageRow> {
    if cells.len() < 4 {
        bail!("items row has {} cells, expected 4", cells.len());
    }
    Ok(PageRow {
        id: cells[0].parse().unwrap_or(0),
        name: cells[1].clone(),
        value: cells[2].parse().unwrap_or(0),
        group_name: cells[3].clone(),
    })
}

fn quote_ident(name: &str) -> Result<String> {
    if name.is_empty() || !name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
        bail!("invalid table name: {name:?}");
    }
    Ok(format!("\"{name}\""))
}

/// 本切片只允许单条 SELECT/WITH。对齐官方只读预览意图，但拒绝写操作。
/// 防护留在门面，不会为了“接通”官方 driver 而删除。
pub fn assert_readonly_select(sql: &str) -> Result<&str> {
    let trimmed = sql.trim().trim_end_matches(';').trim();
    if trimmed.is_empty() {
        bail!("empty query / 查询为空");
    }
    if trimmed.contains(';') {
        bail!("multiple statements are not allowed / 不允许多条语句");
    }
    let lower = trimmed.to_ascii_lowercase();
    if lower.contains("--") || lower.contains("/*") {
        bail!("SQL comments are not allowed in this slice / 本切片不允许 SQL 注释");
    }
    let first = lower.split_whitespace().next().unwrap_or("");
    if first != "select" && first != "with" {
        bail!("only read-only SELECT/WITH is allowed / 仅允许只读 SELECT");
    }
    let padded = format!(" {lower} ");
    const BLOCKED: &[&str] = &[
        " insert ",
        " update ",
        " delete ",
        " drop ",
        " alter ",
        " create ",
        " truncate ",
        " attach ",
        " detach ",
        " pragma ",
        " replace ",
        " vacuum ",
        " reindex ",
        " grant ",
        " revoke ",
    ];
    for token in BLOCKED {
        if padded.contains(token) {
            bail!("write/admin statement rejected / 拒绝写或管理语句");
        }
    }
    Ok(trimmed)
}

/// 提取的官方 `wrap_select_with_limit`。`limit <= 0` 时官方不包裹。
pub fn wrap_select_with_limit(sql: &str, limit: i64, offset: i64) -> String {
    official_wrap_select_with_limit(sql, limit, offset)
}

/// 门面页大小上限：官方实现若因已有 LIMIT 而跳过包裹，这里仍套一层（仅用于已通过只读检查的 SELECT/WITH）。
pub(crate) fn wrap_select_with_page_cap(sql: &str, limit: i64, offset: i64) -> String {
    let limit = limit.max(1);
    let offset = offset.max(0);
    let wrapped = official_wrap_select_with_limit(sql, limit, offset);
    if wrapped.contains("__omnipanel_wrap__") {
        wrapped
    } else {
        format!("SELECT * FROM ({sql}) AS __omnipanel_wrap__ LIMIT {limit} OFFSET {offset}")
    }
}

pub fn seed_fixture_db(path: &Path, total: u32) -> Result<()> {
    let _ = TableService::open_and_seed(path, total)?;
    Ok(())
}

fn seed_fixture_db_on(conn: &Connection, total: u32) -> Result<()> {
    let total = if total == 0 { DEFAULT_TOTAL } else { total };
    conn.execute_batch("BEGIN; DELETE FROM items;")?;
    {
        let mut stmt = conn
            .prepare("INSERT INTO items (id, name, value, group_name) VALUES (?1, ?2, ?3, ?4)")?;
        for id in 1..=total {
            let group = format!("g{:02}", id % 20);
            let name = format!("row-{id:06}");
            stmt.execute(params![id, name, (id as i64) * 3, group])?;
        }
    }
    conn.execute_batch("COMMIT;")?;
    Ok(())
}

fn seed_meta_table(conn: &Connection) -> Result<()> {
    conn.execute_batch(
        "CREATE TABLE IF NOT EXISTS meta (
             key TEXT PRIMARY KEY,
             value TEXT NOT NULL
         );",
    )?;
    let existing: i64 = conn.query_row("SELECT COUNT(*) FROM meta", [], |r| r.get(0))?;
    if existing == 20 {
        return Ok(());
    }
    conn.execute_batch("BEGIN; DELETE FROM meta;")?;
    {
        let mut stmt = conn.prepare("INSERT INTO meta (key, value) VALUES (?1, ?2)")?;
        for i in 1..=20 {
            stmt.execute(params![format!("k{i:02}"), format!("v{i:02}")])?;
        }
    }
    conn.execute_batch("COMMIT;")?;
    Ok(())
}
