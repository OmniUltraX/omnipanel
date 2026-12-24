//! Cancellable, timeout-aware readonly query runner.
//!
//! The extracted official `SqliteDriver` opens a fresh connection per call and
//! has no interrupt hook, so a UI-thread `block_on` plus a start-of-query flag
//! cannot stop work that is already running. This runner opens a connection to
//! the *same* fixture file, applies the facade readonly / single-statement /
//! page-cap wrappers, and installs a rusqlite `progress_handler` plus optional
//! `native_slow` test UDF so cancel and timeout actually interrupt the
//! background statement.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use anyhow::{bail, Result};
use rusqlite::{functions::FunctionFlags, types::ValueRef, Connection, OpenFlags};

use crate::table::{
    assert_readonly_select, wrap_select_with_page_cap, CancelToken, PageQuery, QueryResult,
};
use crate::task::{DeliveryGate, RequestId, TaskKind};

/// Default UI / production timeout so Stop cannot leave unbounded work.
pub const QUERY_DEFAULT_TIMEOUT: Duration = Duration::from_secs(30);

#[derive(Debug, Clone)]
pub enum QuerySpec {
    Preview { table: String, query: PageQuery },
    Sql { sql: String, query: PageQuery },
}

#[derive(Debug)]
pub enum QueryTaskError {
    Cancelled,
    TimedOut { elapsed: Duration },
    Failed(anyhow::Error),
}

impl std::fmt::Display for QueryTaskError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Cancelled => write!(f, "query cancelled / 查询已取消"),
            Self::TimedOut { elapsed } => {
                write!(f, "query timed out / 查询超时 ({elapsed:?})")
            }
            Self::Failed(err) => write!(f, "{err:#}"),
        }
    }
}

impl std::error::Error for QueryTaskError {}

impl From<anyhow::Error> for QueryTaskError {
    fn from(value: anyhow::Error) -> Self {
        let msg = value.to_string();
        if msg.contains("cancelled") || msg.contains("取消") || msg.contains("interrupted") {
            Self::Cancelled
        } else {
            Self::Failed(value)
        }
    }
}

pub struct QueryJob {
    pub request_id: RequestId,
    pub tab_id: String,
    pub cancel: CancelToken,
}

/// Build a job in `gate` and run it in a blocking thread. The caller must
/// still check `gate.is_current` before applying the result (close-tab
/// write-back guard).
pub async fn spawn_query(
    db_path: PathBuf,
    tab_id: String,
    spec: QuerySpec,
    gate: DeliveryGate,
    timeout: Option<Duration>,
) -> (QueryJob, Result<QueryResult, QueryTaskError>) {
    let live = gate.begin(&tab_id, TaskKind::DbQuery);
    let job = QueryJob {
        request_id: live.id,
        tab_id: tab_id.clone(),
        cancel: live.cancel.clone(),
    };
    let result = execute_cancellable(db_path, spec, live.cancel.clone(), timeout).await;
    if !gate.is_current(&tab_id, live.id) {
        return (job, Err(QueryTaskError::Cancelled));
    }
    if result.is_ok() {
        gate.complete(&tab_id, live.id);
    }
    (job, result)
}

pub async fn execute_cancellable(
    db_path: impl AsRef<Path>,
    spec: QuerySpec,
    cancel: CancelToken,
    timeout: Option<Duration>,
) -> Result<QueryResult, QueryTaskError> {
    if cancel.is_cancelled() {
        return Err(QueryTaskError::Cancelled);
    }
    let path = db_path.as_ref().to_path_buf();
    let started = Instant::now();
    let cancel_watch = cancel.clone();
    let work = tokio::task::spawn_blocking(move || run_blocking(&path, spec, cancel));
    let joined = if let Some(limit) = timeout {
        match tokio::time::timeout(limit, work).await {
            Ok(join) => join,
            Err(_) => {
                cancel_watch.cancel();
                return Err(QueryTaskError::TimedOut {
                    elapsed: started.elapsed(),
                });
            }
        }
    } else {
        work.await
    };
    match joined {
        Ok(Ok(page)) => {
            if cancel_watch.is_cancelled() {
                Err(QueryTaskError::Cancelled)
            } else {
                Ok(page)
            }
        }
        Ok(Err(err)) => Err(err.into()),
        Err(err) => Err(QueryTaskError::Failed(anyhow::anyhow!("query join: {err}"))),
    }
}

fn run_blocking(path: &Path, spec: QuerySpec, cancel: CancelToken) -> Result<QueryResult> {
    if cancel.is_cancelled() {
        bail!("query cancelled / 查询已取消");
    }
    let conn = Connection::open_with_flags(
        path,
        OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX,
    )?;
    conn.busy_timeout(Duration::from_millis(200))?;
    let flag = cancel.clone();
    conn.progress_handler(16, Some(move || flag.is_cancelled()));
    register_native_slow(&conn, cancel.clone())?;

    match spec {
        QuerySpec::Preview { table, query } => {
            let ident = quote_ident(&table)?;
            let q = query.sanitize();
            let sql = format!(
                "SELECT * FROM {ident} LIMIT {} OFFSET {}",
                q.limit, q.offset
            );
            let page = query_sql(&conn, &sql, cancel.clone())?;
            if cancel.is_cancelled() {
                bail!("query cancelled / 查询已取消");
            }
            let total = count_sql(&conn, &format!("SELECT COUNT(*) FROM {ident}"))?;
            Ok(QueryResult {
                columns: page.columns,
                rows: page.rows,
                rows_affected: page.rows_affected,
                total: Some(total),
            })
        }
        QuerySpec::Sql { sql, query } => {
            let body = assert_readonly_select(&sql)?;
            let q = query.sanitize();
            let wrapped = wrap_select_with_page_cap(body, q.limit as i64, q.offset as i64);
            let page = query_sql(&conn, &wrapped, cancel.clone())?;
            if cancel.is_cancelled() {
                bail!("query cancelled / 查询已取消");
            }
            let count_sql_text =
                format!("SELECT COUNT(*) AS count FROM ({body}) AS __omnipanel_count__");
            let total = count_sql(&conn, &count_sql_text).ok();
            Ok(QueryResult {
                columns: page.columns,
                rows: page.rows,
                rows_affected: page.rows_affected,
                total,
            })
        }
    }
}

fn register_native_slow(conn: &Connection, cancel: CancelToken) -> Result<()> {
    let token = cancel;
    conn.create_scalar_function("native_slow", 1, FunctionFlags::SQLITE_UTF8, move |ctx| {
        let ms: i64 = ctx.get(0)?;
        let deadline = Instant::now() + Duration::from_millis(ms.max(0) as u64);
        while Instant::now() < deadline {
            if token.is_cancelled() {
                return Err(rusqlite::Error::UserFunctionError(
                    "query cancelled / 查询已取消".into(),
                ));
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        Ok(1i64)
    })?;
    Ok(())
}

fn query_sql(conn: &Connection, sql: &str, cancel: CancelToken) -> Result<QueryResult> {
    if cancel.is_cancelled() {
        bail!("query cancelled / 查询已取消");
    }
    let mut stmt = conn.prepare(sql)?;
    let columns: Vec<String> = stmt
        .column_names()
        .into_iter()
        .map(|s| s.to_string())
        .collect();
    let mut rows = Vec::new();
    let mut raw = stmt.query([])?;
    while let Some(row) = raw.next()? {
        if cancel.is_cancelled() {
            bail!("query cancelled / 查询已取消");
        }
        let mut cells = Vec::with_capacity(columns.len());
        for i in 0..columns.len() {
            cells.push(value_to_cell(row.get_ref(i)?));
        }
        rows.push(cells);
    }
    Ok(QueryResult {
        columns,
        rows,
        rows_affected: 0,
        total: None,
    })
}

fn count_sql(conn: &Connection, sql: &str) -> Result<u64> {
    let n: i64 = conn.query_row(sql, [], |row| row.get(0))?;
    Ok(n.max(0) as u64)
}

fn value_to_cell(value: ValueRef<'_>) -> String {
    match value {
        ValueRef::Null => String::new(),
        ValueRef::Integer(v) => v.to_string(),
        ValueRef::Real(v) => v.to_string(),
        ValueRef::Text(v) => String::from_utf8_lossy(v).into_owned(),
        ValueRef::Blob(v) => format!("<blob {} bytes>", v.len()),
    }
}

fn quote_ident(name: &str) -> Result<String> {
    if name.is_empty() || name.chars().any(|c| !c.is_ascii_alphanumeric() && c != '_') {
        bail!("invalid identifier: {name}");
    }
    Ok(format!("\"{name}\""))
}

/// Fixture prompt helper. Delegates to the conservative trusted-prompt
/// check: a last line of `mvp$ sleep 60` is not idle.
pub fn fixture_prompt_idle(plain: &str) -> bool {
    crate::shell_run::is_trusted_idle_prompt(plain)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::table::TableService;
    use std::sync::Arc;
    use tempfile::TempDir;

    fn seeded() -> (TempDir, PathBuf) {
        let dir = TempDir::new().unwrap();
        let path = dir.path().join("fixture.db");
        TableService::open_and_seed(&path, 1_000).unwrap();
        (dir, path)
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn cancel_interrupts_slow_statement() {
        let (_dir, path) = seeded();
        let cancel = CancelToken::new();
        let token = cancel.clone();
        let handle = tokio::spawn(async move {
            execute_cancellable(
                path,
                QuerySpec::Sql {
                    sql: "SELECT id, name FROM items WHERE id <= 3 AND native_slow(800) = 1".into(),
                    query: PageQuery {
                        limit: 10,
                        offset: 0,
                    },
                },
                token,
                Some(Duration::from_secs(5)),
            )
            .await
        });
        tokio::time::sleep(Duration::from_millis(60)).await;
        cancel.cancel();
        let started = Instant::now();
        let err = handle.await.unwrap().unwrap_err();
        assert!(
            matches!(err, QueryTaskError::Cancelled)
                || err.to_string().contains("取消")
                || err.to_string().contains("cancel"),
            "expected cancel, got {err}"
        );
        assert!(
            started.elapsed() < Duration::from_millis(400),
            "cancel must stop background work quickly, elapsed {:?}",
            started.elapsed()
        );
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn timeout_cancels_background_work() {
        let (_dir, path) = seeded();
        let started = Instant::now();
        let err = execute_cancellable(
            path,
            QuerySpec::Sql {
                sql: "SELECT id FROM items WHERE native_slow(800) = 1".into(),
                query: PageQuery {
                    limit: 10,
                    offset: 0,
                },
            },
            CancelToken::new(),
            Some(Duration::from_millis(80)),
        )
        .await
        .unwrap_err();
        assert!(
            matches!(err, QueryTaskError::TimedOut { .. }),
            "expected timeout, got {err}"
        );
        assert!(
            started.elapsed() < Duration::from_millis(400),
            "timeout should not wait for the full statement, elapsed {:?}",
            started.elapsed()
        );
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn closing_query_tab_does_not_apply_late_result() {
        let (_dir, path) = seeded();
        let gate = DeliveryGate::new();
        let tab = "query-tab-1";
        let live = gate.begin(tab, TaskKind::DbQuery);
        let cancel = live.cancel.clone();
        let path2 = path.clone();
        let handle = tokio::spawn(async move {
            execute_cancellable(
                path2,
                QuerySpec::Sql {
                    sql: "SELECT id, name FROM items WHERE id <= 3 AND native_slow(300) = 1".into(),
                    query: PageQuery {
                        limit: 10,
                        offset: 0,
                    },
                },
                cancel,
                Some(Duration::from_secs(5)),
            )
            .await
        });
        tokio::time::sleep(Duration::from_millis(40)).await;
        gate.close_tab(tab);
        let _late = handle.await.unwrap();
        assert!(
            !gate.is_current(tab, live.id),
            "closed tab must drop the request id so UI write-back is skipped"
        );
        // Fast path via spawn_query should also report cancelled after close.
        let gate = DeliveryGate::new();
        let tab = "query-tab-2";
        let path = Arc::new(path);
        let gate2 = gate.clone();
        let path3 = (*path).clone();
        let join = tokio::spawn(async move {
            spawn_query(
                path3,
                tab.to_string(),
                QuerySpec::Sql {
                    sql: "SELECT id FROM items WHERE id <= 3 AND native_slow(250) = 1".into(),
                    query: PageQuery {
                        limit: 10,
                        offset: 0,
                    },
                },
                gate2,
                Some(Duration::from_secs(5)),
            )
            .await
        });
        tokio::time::sleep(Duration::from_millis(40)).await;
        let started_id = gate.current_id(tab).expect("job started");
        gate.close_tab(tab);
        let (job, result) = join.await.unwrap();
        assert_eq!(job.request_id, started_id);
        assert!(matches!(result, Err(QueryTaskError::Cancelled)));
        assert!(!gate.is_current(tab, job.request_id));
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn readonly_and_page_cap_still_hold() {
        let (_dir, path) = seeded();
        let page = execute_cancellable(
            &path,
            QuerySpec::Sql {
                sql: "SELECT id, name FROM items".into(),
                query: PageQuery {
                    limit: 5,
                    offset: 0,
                },
            },
            CancelToken::new(),
            Some(Duration::from_secs(5)),
        )
        .await
        .unwrap();
        assert_eq!(page.rows.len(), 5);
        assert_eq!(page.total, Some(1000));

        let err = execute_cancellable(
            path,
            QuerySpec::Sql {
                sql: "DELETE FROM items".into(),
                query: PageQuery {
                    limit: 5,
                    offset: 0,
                },
            },
            CancelToken::new(),
            Some(Duration::from_secs(2)),
        )
        .await
        .unwrap_err();
        let msg = err.to_string();
        assert!(
            msg.contains("只读") || msg.to_ascii_lowercase().contains("select"),
            "{msg}"
        );
    }
}
