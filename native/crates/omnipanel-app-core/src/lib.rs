//! OmniPanel Native 应用核心层（无 UI 依赖，可无头测试）。
//!
//! 架构分层：`bin → modules/* → omnipanel-ui / omnipanel-app-core → crates/*`。
//! 本 crate 聚合共享领域内核（ssh / ai / db / error）并向上提供：
//! 事件总线（`events`）、命令注册表（`commands`）、模块元数据（`modules`）与
//! 应用核心容器（`app_core`）。UI crate 不应直接依赖 keyring / russh / 业务库路径。

pub mod app_core;
pub mod commands;
pub mod events;
pub mod modules;
pub mod output_pump;

pub mod ai;
pub mod commandbar;
pub mod connections;
pub mod feed_search;
pub mod inline_ai;
pub mod local_pty_core;
mod paste;
mod paths;
mod pty_capture;
mod query_async;
pub mod real_session_checks;
pub mod session_transport;
mod shell_run;
mod ssh_fixture;
mod ssh_link;
pub mod terminal_commandbar_checks;
pub use omnipanel_ssh::{SshAuth, SshConfig, probe_host_key};
mod table;
mod task;
mod vt;
pub mod workspace;

pub use connections::{
    ConnectionKind, ConnectionRecord, ConnectionStore, FIXTURE_SQLITE_ID, FIXTURE_SSH_ID,
    GROUP_LOCAL, LOCAL_SHELL_ID, is_allowed_loopback_host, may_login_in_process_fixture,
    rail_connection_meta,
};
pub use inline_ai::{
    AiTimelineTurn, ConfirmState, exercise_inline_ai_timeline, session_tab_title,
    toolbar_size_chip, tui_takes_full_pane, used_snapshot_rows,
};
pub use paste::{
    apply_paste_to_line, encode_pty_paste, exercise_paste_enter_routes_ai, exercise_terminal_paste,
    exercise_top_paste_control_keys, visible_paste_text,
};
pub use output_pump::{
    DEFAULT_PUMP_POLL_INTERVAL, OutputPump, OutputSource, PumpBatch, PumpDrain,
};
pub use paths::{
    InstanceLock, KEYRING_SERVICE, NativePaths, UPDATER_ENABLED, data_root_from_env,
    default_data_root,
};
pub use pty_capture::{
    CaptureOutcome, PTY_CAPTURE_DEFAULT_TIMEOUT, PtyExecBridge, TOOL_RESULT_HEADER,
};
pub use query_async::{
    QUERY_DEFAULT_TIMEOUT, QuerySpec, QueryTaskError, execute_cancellable, fixture_prompt_idle,
    spawn_query,
};
pub use shell_run::{
    Osc133, FIXTURE_PROMPT, ShellPromptTracker, ShellRunState, decide_passthrough_enter_at_pty,
    effective_typed_line, exercise_fixture_busy_gate, input_line_at_pty, is_trusted_idle_prompt,
    visible_text_after_prompt,
};
pub use ssh_fixture::{
    FixtureServer, LocalSshFixture, start_local_ssh_fixture, start_ssh_fixture_with_public_key,
};
pub use ssh_link::{
    SshLink, SshLinkEvent, SshLinkStatus, connect_local_session, connect_verified_ssh,
    output_backpressure_bound, spawn_local_pty,
};
pub use table::{
    CancelToken, PageQuery, PageRow, QueryResult, TablePage, TableService, assert_readonly_select,
    seed_fixture_db, wrap_select_with_limit,
};
pub use task::{DeliveryGate, LiveTask, RequestId, TaskKind, TaskRegistry};
pub use vt::{
    DEFAULT_HISTORY_LINES, Rgb as VtRgb, TerminalSnapshot, VtCell, VtTerminal,
    extract_selected_text,
};
pub use workspace::{
    ModuleKind as WorkspaceModule, TabId, TabKind as WorkspaceTabKind, Workspace, WorkspaceTab,
};

/// The fixture query path now calls the extracted official `SqliteDriver`
/// (`omnipanel-db-sqlite`, from the 0.8.58 checkout). See that crate's
/// `ORIGIN.md`. The official tree was not modified and `host`/other engines
/// were not pulled in. Read-only, cancel, and page-size caps stay in this
/// facade; they are not removed to "wire up" the driver.
pub const OFFICIAL_DB_REUSE_STATUS: &str = "extracted official 0.8.58 SqliteDriver in omnipanel-db-sqlite; facade calls DbDriver; official checkout unmodified; host/all-engines not enabled";

use std::collections::HashMap;
use std::sync::Arc;

use anyhow::{Context, Result};

/// 进程内聚合门面。所有副作用都落在 [`NativePaths`] 下。
/// Default SSH session id used by the legacy single-session API and self-test prefix.
pub const DEFAULT_SSH_SESSION: &str = "default";

pub struct AppServices {
    pub paths: NativePaths,
    table: Option<TableService>,
    fixture: Option<LocalSshFixture>,
    sessions: HashMap<String, SshLink>,
}

impl AppServices {
    pub fn open_normal(paths: NativePaths) -> Result<Self> {
        paths.ensure()?;
        Ok(Self {
            paths,
            table: None,
            fixture: None,
            sessions: HashMap::new(),
        })
    }

    pub fn open(paths: NativePaths) -> Result<Self> {
        paths.ensure()?;
        let db_path = paths.fixture_db();
        let table = TableService::open_and_seed(&db_path, 100_000)
            .with_context(|| format!("open fixture db {}", db_path.display()))?;
        Ok(Self {
            paths,
            table: Some(table),
            fixture: None,
            sessions: HashMap::new(),
        })
    }

    pub fn table(&self) -> &TableService {
        self.table.as_ref().expect("database is fixture-only")
    }

    pub fn query_page(&self, query: PageQuery) -> Result<TablePage> {
        self.table
            .as_ref()
            .context("database deferred in normal mode")?
            .query(query)
    }

    pub fn list_tables(&self) -> Result<Vec<String>> {
        self.table
            .as_ref()
            .context("database deferred in normal mode")?
            .list_tables()
    }

    pub fn preview_table(&self, table: &str, query: PageQuery) -> Result<QueryResult> {
        self.table
            .as_ref()
            .context("database deferred in normal mode")?
            .preview(table, query)
    }

    pub fn execute_readonly(&self, sql: &str, query: PageQuery) -> Result<QueryResult> {
        self.table
            .as_ref()
            .context("database deferred in normal mode")?
            .execute_readonly(sql, query)
    }

    pub fn fixture(&self) -> Option<&LocalSshFixture> {
        self.fixture.as_ref()
    }

    pub fn ssh(&self) -> Option<&SshLink> {
        self.session(DEFAULT_SSH_SESSION)
    }

    pub fn ssh_mut(&mut self) -> Option<&mut SshLink> {
        self.sessions.get_mut(DEFAULT_SSH_SESSION)
    }

    pub fn session(&self, session_id: &str) -> Option<&SshLink> {
        self.sessions.get(session_id)
    }

    pub fn session_ids(&self) -> Vec<String> {
        self.sessions.keys().cloned().collect()
    }

    /// 启动仅监听 127.0.0.1 的 russh 测试服务，并准备好连接配置。
    pub async fn ensure_local_ssh_fixture(&mut self) -> Result<&LocalSshFixture> {
        if self.fixture.is_none() {
            self.fixture = Some(start_local_ssh_fixture().await?);
        }
        Ok(self.fixture.as_ref().unwrap())
    }

    pub fn ssh_config_for_fixture(&self) -> Result<SshConfig> {
        let fx = self
            .fixture
            .as_ref()
            .context("SSH fixture is not running")?;
        Ok(SshConfig {
            host: fx.host.clone(),
            port: fx.port,
            user: fx.user.clone(),
            auth: SshAuth::Password {
                password: fx.password.clone(),
            },
            public_ip: None,
        })
    }

    pub async fn connect_fixture_ssh(&mut self, cols: u16, rows: u16) -> Result<Arc<SshLink>> {
        self.connect_fixture_ssh_session(DEFAULT_SSH_SESSION, cols, rows)
            .await
    }

    /// Open an independent fixture SSH session. Existing sessions with other ids stay up.
    pub async fn connect_fixture_ssh_session(
        &mut self,
        session_id: &str,
        cols: u16,
        rows: u16,
    ) -> Result<Arc<SshLink>> {
        if let Some(existing) = self.sessions.remove(session_id) {
            existing.disconnect().await;
        }
        let _ = self.ensure_local_ssh_fixture().await?;
        let config = self.ssh_config_for_fixture()?;
        let link = connect_local_session(config, cols, rows).await?;
        let handle = Arc::new(link.clone_handle());
        self.sessions.insert(session_id.to_string(), link);
        Ok(handle)
    }

    pub async fn disconnect_ssh(&mut self) {
        self.disconnect_session(DEFAULT_SSH_SESSION).await;
    }

    pub async fn disconnect_session(&mut self, session_id: &str) {
        if let Some(existing) = self.sessions.remove(session_id) {
            existing.disconnect().await;
        }
    }

    pub async fn disconnect_all_ssh(&mut self) {
        let ids: Vec<String> = self.sessions.keys().cloned().collect();
        for id in ids {
            self.disconnect_session(&id).await;
        }
    }
}

/// 无窗口自检：真实 SSH 协议 + 夹具库分页。成功返回 Ok。
pub async fn run_headless_self_test(paths: NativePaths) -> Result<String> {
    let mut services = AppServices::open(paths)?;
    let page = services.query_page(PageQuery {
        limit: 50,
        offset: 0,
    })?;
    anyhow::ensure!(
        page.total == 100_000,
        "expected 100000 rows, got {}",
        page.total
    );
    anyhow::ensure!(
        page.rows.len() == 50,
        "expected page size 50, got {}",
        page.rows.len()
    );
    anyhow::ensure!(page.rows[0].id == 1, "first row should be id=1");
    anyhow::ensure!(
        services
            .query_page(PageQuery {
                limit: 50,
                offset: 99_950,
            })?
            .rows
            .last()
            .map(|r| r.id)
            == Some(100_000),
        "last page should end at 100000"
    );

    let _fx = services.ensure_local_ssh_fixture().await?;
    let link = services.connect_fixture_ssh(80, 24).await?;
    link.write(b"echo MVP-SSH-OK\n")?;
    let found = link
        .wait_output_contains("MVP-SSH-OK", std::time::Duration::from_secs(8))
        .await?;
    anyhow::ensure!(found, "did not observe MVP-SSH-OK in SSH/PTY output");

    link.write(b"echo MVP-CASE-OK\n")?;
    anyhow::ensure!(
        link.wait_output_contains("MVP-CASE-OK", std::time::Duration::from_secs(8))
            .await?,
        "did not observe uppercase MVP-CASE-OK"
    );
    link.write(b"sleep 20\n")?;
    tokio::time::sleep(std::time::Duration::from_millis(400)).await;
    link.write(&[0x03])?;
    link.write(b"echo AFTER-INT\n")?;
    anyhow::ensure!(
        link.wait_output_contains("AFTER-INT", std::time::Duration::from_secs(8))
            .await?,
        "Ctrl+C did not interrupt sleep so the following echo could run"
    );
    let tables = services.list_tables()?;
    anyhow::ensure!(
        tables.iter().any(|t| t == "items") && tables.iter().any(|t| t == "meta"),
        "fixture tables should include items and meta, got {tables:?}"
    );
    let preview = services.preview_table(
        "items",
        PageQuery {
            limit: 50,
            offset: 50,
        },
    )?;
    anyhow::ensure!(preview.rows.len() == 50, "preview page size");
    anyhow::ensure!(preview.total == Some(100_000), "preview total");
    anyhow::ensure!(
        preview.rows[0][0] == "51",
        "preview offset 50 should start at id 51, got {:?}",
        preview.rows[0]
    );

    let meta = services.preview_table(
        "meta",
        PageQuery {
            limit: 20,
            offset: 0,
        },
    )?;
    anyhow::ensure!(meta.total == Some(20), "meta total");
    anyhow::ensure!(meta.rows.len() == 20, "meta rows");

    let sel = services.execute_readonly(
        "SELECT id, name FROM items WHERE id <= 3",
        PageQuery {
            limit: 50,
            offset: 0,
        },
    )?;
    anyhow::ensure!(sel.rows.len() == 3, "readonly select should return 3 rows");
    anyhow::ensure!(sel.columns.contains(&"id".into()), "columns from select");

    let write_err = services
        .execute_readonly(
            "DELETE FROM items",
            PageQuery {
                limit: 10,
                offset: 0,
            },
        )
        .expect_err("writes must be rejected");
    anyhow::ensure!(
        write_err.to_string().contains("只读")
            || write_err
                .to_string()
                .to_ascii_lowercase()
                .contains("select")
            || write_err.to_string().contains("write"),
        "unexpected write error: {write_err:#}"
    );

    // Resize the live PTY and read stty size (rows cols).
    link.resize(40, 12)?;
    tokio::time::sleep(std::time::Duration::from_millis(200)).await;
    link.write(b"stty size\n")?;
    anyhow::ensure!(
        link.wait_output_contains("12 40", std::time::Duration::from_secs(8))
            .await?,
        "PTY resize should be visible to stty size as '12 40'"
    );
    services.disconnect_ssh().await;

    let mut vt = VtTerminal::new(40, 8);
    vt.advance(b"hello-mvp\r\n");
    let snap = vt.snapshot();
    anyhow::ensure!(
        snap.plain_text().contains("hello-mvp"),
        "vt grid missing hello-mvp: {:?}",
        snap.plain_text()
    );

    let mut vt = VtTerminal::new(20, 6);
    vt.advance(b"PROMPT");
    anyhow::ensure!(!vt.snapshot().alt_screen, "primary buffer at start");
    vt.advance(b"\x1b[?1049h");
    vt.advance(b"TOP-ALT");
    let alt = vt.snapshot();
    anyhow::ensure!(alt.alt_screen, "CSI ?1049h should enter the alt screen");
    anyhow::ensure!(
        alt.plain_text().contains("TOP-ALT"),
        "alt screen should show TOP-ALT: {:?}",
        alt.plain_text()
    );
    anyhow::ensure!(
        !alt.plain_text().contains("PROMPT"),
        "alt screen should not show the primary prompt: {:?}",
        alt.plain_text()
    );
    vt.advance(b"\x1b[?1049l");
    let primary = vt.snapshot();
    anyhow::ensure!(
        !primary.alt_screen,
        "CSI ?1049l should leave the alt screen"
    );
    anyhow::ensure!(
        primary.plain_text().contains("PROMPT"),
        "leaving alt screen should restore primary: {:?}",
        primary.plain_text()
    );
    anyhow::ensure!(
        !primary.plain_text().contains("TOP-ALT"),
        "primary should not keep alt contents after 1049l: {:?}",
        primary.plain_text()
    );

    vt.resize(40, 10);
    let resized = vt.snapshot();
    anyhow::ensure!(
        resized.cols == 40 && resized.rows == 10,
        "vt resize snapshot size"
    );
    anyhow::ensure!(
        resized.plain_text().contains("PROMPT"),
        "resize should keep primary text: {:?}",
        resized.plain_text()
    );

    anyhow::ensure!(
        services
            .table()
            .driver_backend()
            .contains("extracted official 0.8.58 SqliteDriver"),
        "facade must call the extracted official driver"
    );

    let mut color_vt = VtTerminal::new(40, 4);
    color_vt.advance(b"\x1b[31mR\x1b[0m\x1b[38;2;1;2;3mT\x1b[0m");
    let color_snap = color_vt.snapshot();
    anyhow::ensure!(
        color_snap.cells[0][0].fg == crate::vt::ANSI_16[1],
        "16-color red fg"
    );
    let t_idx = color_snap.lines[0].find('T').expect("truecolor T");
    anyhow::ensure!(
        color_snap.cells[0][t_idx].fg == crate::vt::Rgb::new(1, 2, 3),
        "truecolor fg"
    );

    let mut hist = VtTerminal::new_with_history(20, 4, 40);
    for i in 0..16 {
        hist.advance(format!("H{i:02}\r\n").as_bytes());
    }
    hist.scroll_delta(12);
    anyhow::ensure!(hist.display_offset() > 0, "scroll history");
    hist.scroll_to_bottom();
    anyhow::ensure!(hist.display_offset() == 0, "return to bottom");
    anyhow::ensure!(
        crate::vt::extract_selected_text(&color_snap.cells, (0, 0), (0, 0)).starts_with('R'),
        "selection should copy the red R"
    );

    // Independent multi-tab SSH sessions (same fixture listener, separate PTYs).
    let link_a = services
        .connect_fixture_ssh_session("tab-a", 80, 24)
        .await?;
    let link_b = services
        .connect_fixture_ssh_session("tab-b", 80, 24)
        .await?;
    link_a.write(b"echo SESSION-A-ONLY\n")?;
    anyhow::ensure!(
        link_a
            .wait_output_contains("SESSION-A-ONLY", std::time::Duration::from_secs(8))
            .await?,
        "session A should see its own echo"
    );
    tokio::time::sleep(std::time::Duration::from_millis(200)).await;
    let b_early = link_b.try_recv_all();
    let b_early_text: String = b_early
        .iter()
        .filter_map(|ev| match ev {
            SshLinkEvent::Data(bytes) => Some(String::from_utf8_lossy(bytes).into_owned()),
            _ => None,
        })
        .collect();
    anyhow::ensure!(
        !b_early_text.contains("SESSION-A-ONLY"),
        "session B must not receive session A's echo: {b_early_text:?}"
    );
    link_b.write(b"echo SESSION-B-ONLY\n")?;
    anyhow::ensure!(
        link_b
            .wait_output_contains("SESSION-B-ONLY", std::time::Duration::from_secs(8))
            .await?,
        "session B should see its own echo"
    );
    services.disconnect_session("tab-a").await;
    anyhow::ensure!(
        services.session("tab-a").is_none(),
        "closed session should be removed"
    );
    anyhow::ensure!(
        services.session("tab-b").is_some(),
        "other session should stay connected after close"
    );
    services.disconnect_all_ssh().await;

    // Isolated connection metadata (no secrets).
    let mut store = crate::connections::ConnectionStore::open(&services.paths)?;
    store.add_ssh_loopback("selftest-ssh", "自检 loopback", "127.0.0.1", 22, "test")?;
    let raw = std::fs::read_to_string(services.paths.connections_path())?;
    anyhow::ensure!(
        !raw.contains("password"),
        "connections.json must not store passwords"
    );

    // AI: unconfigured + clearly labeled mock. No credentials, no auto-exec.
    use crate::ai::{
        AiEvent, AiProvider, LabeledMockProvider, StreamSession, UnconfiguredProvider,
    };
    let unconfigured = UnconfiguredProvider
        .start(StreamSession::new("self-unconf", "帮我写一条命令"))
        .await;
    anyhow::ensure!(
        matches!(unconfigured, Err(crate::ai::AiError::Unconfigured { .. })),
        "missing keys must stay unconfigured, got {unconfigured:?}"
    );
    let mock_evs = LabeledMockProvider::new()
        .collect_all(crate::ai::StreamSession::new("self-mock", "帮我列出当前目录").labeled_mock())
        .await?;
    anyhow::ensure!(
        mock_evs
            .iter()
            .any(|e| matches!(e, AiEvent::Notice { text } if text.contains("本地 mock"))),
        "mock stream must be labeled"
    );
    let proposed = mock_evs.iter().find_map(|e| match e {
        AiEvent::CommandProposed(cmd) => Some(cmd),
        _ => None,
    });
    let proposed = proposed.context("mock should propose a command")?;
    anyhow::ensure!(!proposed.auto_execute, "AI commands must not auto-execute");

    // Mock must follow an echo request; cancel writes nothing; approve writes
    // only to the named current fixture session.
    use crate::ai::{ApprovalDecision, ApprovalOutcome, resolve_approved_write};
    let link_echo_a = services
        .connect_fixture_ssh_session("tab-echo-a", 80, 24)
        .await?;
    let link_echo_b = services
        .connect_fixture_ssh_session("tab-echo-b", 80, 24)
        .await?;
    let cancel_evs = LabeledMockProvider::new()
        .collect_all(
            crate::ai::StreamSession::new("tab-echo-a", "只生令: echo MOCK-CANCEL")
                .labeled_mock()
                .with_target("本地 SSH 夹具 · 会话 tab-echo-a"),
        )
        .await?;
    let cancel_cmd = cancel_evs
        .iter()
        .find_map(|e| match e {
            AiEvent::CommandProposed(cmd) => Some(cmd.clone()),
            _ => None,
        })
        .context("echo cancel proposal")?;
    anyhow::ensure!(
        cancel_cmd.command == "echo MOCK-CANCEL",
        "mock ignored the echo request: {}",
        cancel_cmd.command
    );
    anyhow::ensure!(
        cancel_cmd.execution_preview().contains("tab-echo-a")
            && cancel_cmd.execution_preview().contains("当前夹具会话")
            && !cancel_cmd.execution_preview().contains("将在主机执行"),
        "preview must name the fixture session: {}",
        cancel_cmd.execution_preview()
    );
    anyhow::ensure!(
        matches!(
            resolve_approved_write(&cancel_cmd, ApprovalDecision::Cancel, "tab-echo-a"),
            ApprovalOutcome::Cancelled
        ),
        "cancel must not produce a PTY write"
    );
    tokio::time::sleep(std::time::Duration::from_millis(200)).await;
    let a_after_cancel: String = link_echo_a
        .try_recv_all()
        .iter()
        .filter_map(|ev| match ev {
            SshLinkEvent::Data(bytes) => Some(String::from_utf8_lossy(bytes).into_owned()),
            _ => None,
        })
        .collect();
    anyhow::ensure!(
        !a_after_cancel.contains("MOCK-CANCEL"),
        "cancelled proposal must not reach session A PTY: {a_after_cancel:?}"
    );

    let approve_evs = LabeledMockProvider::new()
        .collect_all(
            crate::ai::StreamSession::new("tab-echo-b", "只生令: echo MOCK-ROUND4")
                .labeled_mock()
                .with_target("本地 SSH 夹具 · 会话 tab-echo-b"),
        )
        .await?;
    let approve_cmd = approve_evs
        .iter()
        .find_map(|e| match e {
            AiEvent::CommandProposed(cmd) => Some(cmd.clone()),
            _ => None,
        })
        .context("echo approve proposal")?;
    anyhow::ensure!(
        approve_cmd.command == "echo MOCK-ROUND4",
        "second echo request must not become ls or the previous token: {}",
        approve_cmd.command
    );
    anyhow::ensure!(
        matches!(
            resolve_approved_write(&approve_cmd, ApprovalDecision::Approve, "tab-echo-a"),
            ApprovalOutcome::Refused { .. }
        ),
        "approval for a different session must be refused"
    );
    let write = resolve_approved_write(&approve_cmd, ApprovalDecision::Approve, "tab-echo-b");
    let ApprovalOutcome::Write { session_id, bytes } = write else {
        anyhow::bail!("expected write to tab-echo-b, got {write:?}");
    };
    anyhow::ensure!(session_id == "tab-echo-b");
    link_echo_b.write(&bytes)?;
    anyhow::ensure!(
        link_echo_b
            .wait_output_contains("MOCK-ROUND4", std::time::Duration::from_secs(8))
            .await?,
        "approved echo must run only on the current fixture session"
    );
    tokio::time::sleep(std::time::Duration::from_millis(200)).await;
    let a_after_approve: String = link_echo_a
        .try_recv_all()
        .iter()
        .filter_map(|ev| match ev {
            SshLinkEvent::Data(bytes) => Some(String::from_utf8_lossy(bytes).into_owned()),
            _ => None,
        })
        .collect();
    anyhow::ensure!(
        !a_after_approve.contains("MOCK-ROUND4"),
        "approved echo must not appear on the other session: {a_after_approve:?}"
    );
    services.disconnect_session("tab-echo-a").await;
    services.disconnect_session("tab-echo-b").await;

    // Added loopback metadata stays unconnected; login to port 22 is refused
    // when the fixture is on another port. Do not open a socket to :22.
    let fx_port = services.fixture().map(|f| f.port).context("fixture port")?;
    let added = store
        .all()
        .iter()
        .find(|r| r.id == "selftest-ssh")
        .cloned()
        .context("selftest-ssh record")?;
    anyhow::ensure!(
        crate::rail_connection_meta(&added, false) == "127.0.0.1:22 · 未连接",
        "added loopback must display as unconnected"
    );
    if fx_port != 22 {
        anyhow::ensure!(
            crate::may_login_in_process_fixture(&added, fx_port).is_err(),
            "must refuse login to port 22 when the fixture is on {fx_port}"
        );
    }

    // Round 5: cancellable query + HTTP fixture orchestrator (not a real model).
    use crate::ai::http_fixture::LabeledHttpFixture;
    use crate::ai::{
        OFFICIAL_CORE_GAPS, OpenAiCompatibleAdapter, Orchestrator, SHELL_AGENT_GAPS,
        exercise_official_http_orchestrator, exercise_official_multi_step,
    };
    use crate::query_async::{QuerySpec, QueryTaskError, execute_cancellable, spawn_query};
    use crate::task::DeliveryGate;
    anyhow::ensure!(!SHELL_AGENT_GAPS.is_empty(), "document official agent gaps");
    let db_path = services.table().fixture_path().to_path_buf();
    let cancel = crate::CancelToken::new();
    let token = cancel.clone();
    let path = db_path.clone();
    let handle = tokio::spawn(async move {
        execute_cancellable(
            path,
            QuerySpec::Sql {
                sql: "SELECT id FROM items WHERE id <= 3 AND native_slow(800) = 1".into(),
                query: PageQuery {
                    limit: 10,
                    offset: 0,
                },
            },
            token,
            Some(std::time::Duration::from_secs(5)),
        )
        .await
    });
    tokio::time::sleep(std::time::Duration::from_millis(60)).await;
    cancel.cancel();
    let qerr = handle.await?.unwrap_err();
    anyhow::ensure!(
        matches!(qerr, QueryTaskError::Cancelled) || qerr.to_string().contains("取消"),
        "slow query must be cancellable, got {qerr}"
    );
    let terr = execute_cancellable(
        db_path.clone(),
        QuerySpec::Sql {
            sql: "SELECT id FROM items WHERE native_slow(800) = 1".into(),
            query: PageQuery {
                limit: 10,
                offset: 0,
            },
        },
        crate::CancelToken::new(),
        Some(std::time::Duration::from_millis(80)),
    )
    .await
    .unwrap_err();
    anyhow::ensure!(
        matches!(terr, QueryTaskError::TimedOut { .. }),
        "expected timeout, got {terr}"
    );

    let gate = DeliveryGate::new();
    let tab = "self-query-close";
    let gate2 = gate.clone();
    let path = db_path.clone();
    let join = tokio::spawn(async move {
        spawn_query(
            path,
            tab.to_string(),
            QuerySpec::Sql {
                sql: "SELECT id FROM items WHERE id <= 3 AND native_slow(300) = 1".into(),
                query: PageQuery {
                    limit: 10,
                    offset: 0,
                },
            },
            gate2,
            Some(std::time::Duration::from_secs(5)),
        )
        .await
    });
    tokio::time::sleep(std::time::Duration::from_millis(40)).await;
    anyhow::ensure!(gate.current_id(tab).is_some(), "query job should start");
    gate.close_tab(tab);
    let (_job, closed) = join.await?;
    anyhow::ensure!(
        matches!(closed, Err(QueryTaskError::Cancelled)),
        "closing a query tab must drop late write-back, got {closed:?}"
    );

    let orch = Orchestrator::new();
    let first = orch.begin("self-ai-retry");
    orch.cancel("self-ai-retry", first.request_id);
    let second = orch.begin("self-ai-retry");
    anyhow::ensure!(first.request_id != second.request_id);
    anyhow::ensure!(!orch.accepts("self-ai-retry", first.request_id));
    orch.close_tab("self-ai-retry");

    let fx_http = LabeledHttpFixture::start().await?;
    let adapter = OpenAiCompatibleAdapter::labeled_loopback_fixture(fx_http.base_url.clone())?;
    let evs = adapter
        .stream(
            crate::ai::StreamSession::new("self-http", "hello fixture").labeled_mock(),
            crate::CancelToken::new(),
        )
        .await?;
    anyhow::ensure!(
        evs.iter()
            .any(|e| matches!(e, AiEvent::Notice { text } if text.contains("不是真实模型"))),
        "HTTP fixture must be labeled"
    );
    anyhow::ensure!(evs.iter().any(|e| matches!(e, AiEvent::TextDelta { .. })));
    anyhow::ensure!(evs.iter().any(|e| matches!(e, AiEvent::Done { .. })));
    let evs = adapter
        .stream(
            crate::ai::StreamSession::new("self-http-err", "FIXTURE-ERROR").labeled_mock(),
            crate::CancelToken::new(),
        )
        .await?;
    anyhow::ensure!(
        evs.iter().any(|e| matches!(e, AiEvent::Failed { .. })),
        "HTTP fixture error"
    );
    // Official InternalOrchestrator via a dedicated loopback HTTP SSE fixture
    // (tool-call protocol). Labeled; not a real model. The previous adapter
    // test does not send `tools`, so it stays on the text-only fixture path.
    exercise_official_http_orchestrator()
        .await
        .context("official InternalOrchestrator HTTP SSE / tool-call fixture")?;
    exercise_official_multi_step()
        .await
        .context("official multi-step IR/HTTP live PTY second proposal")?;
    anyhow::ensure!(
        !OFFICIAL_CORE_GAPS.is_empty(),
        "remaining official gaps must stay documented"
    );
    fx_http.stop().await;

    let mut exit_tracker = ShellPromptTracker::new();
    exit_tracker.on_pty_bytes(b"\x1b]133;A\x07mvp$ ", "mvp$ ", false);
    exit_tracker.on_pty_bytes(
        b"\x1b]133;C\x07\x1b]133;D;0\x07\x1b]133;A\x07mvp$ ",
        "mvp$\nmvp$ ",
        false,
    );
    anyhow::ensure!(
        exit_tracker.last_exit_code == Some(0)
            && exit_tracker.status_suffix().contains("上次退出码 0"),
        "OSC 133 D exit code should appear in the status suffix, got {:?} {}",
        exit_tracker.last_exit_code,
        exit_tracker.status_suffix()
    );

    let busy_link = services
        .connect_fixture_ssh_session("tab-busy-gate", 80, 24)
        .await?;
    exercise_fixture_busy_gate(busy_link.as_ref())
        .await
        .context("fixture PTY busy/TUI gate (sleep + primary-buffer top)")?;
    busy_link.disconnect().await;

    let paste_link = services
        .connect_fixture_ssh_session("tab-terminal-paste", 80, 24)
        .await?;
    crate::exercise_terminal_paste(paste_link.as_ref())
        .await
        .context("fixture PTY clipboard paste (bracketed, CJK, no auto-exec)")?;
    paste_link.disconnect().await;

    let paste_enter_link = services
        .connect_fixture_ssh_session("tab-paste-enter-route", 80, 24)
        .await?;
    crate::exercise_paste_enter_routes_ai(paste_enter_link.as_ref())
        .await
        .context(
            "fixture PTY paste + Enter must RouteAi with Ctrl+U, not bash command-not-found",
        )?;
    paste_enter_link.disconnect().await;

    let top_keys_link = services
        .connect_fixture_ssh_session("tab-top-paste-keys", 80, 24)
        .await?;
    crate::exercise_top_paste_control_keys(top_keys_link.as_ref())
        .await
        .context("fixture top + paste Ctrl+C recovery (q logged separately, not implied)")?;
    top_keys_link.disconnect().await;

    exercise_inline_ai_timeline().map_err(|e| anyhow::anyhow!("inline ai timeline: {e}"))?;

    Ok(format!(
        "self-test ok: sqlite total={} page0={} tables={} ssh-output-seen vt-ok keys-ok alt-screen-ok resize-ok readonly-select-ok driver-sqlite-ok color-ok scroll-ok selection-ok multi-session-ok connections-ok ai-unconfigured-ok ai-mock-labeled-ok ai-mock-echo-ok mock-cancel-no-pty-ok mock-approve-current-session-ok conn-status-unconnected-ok login-policy-ok query-cancel-ok query-timeout-ok query-close-tab-no-writeback-ok ai-http-fixture-sse-ok ai-orchestrator-retry-ok pty-busy-sleep-no-ai-ok pty-busy-top-primary-no-ai-ok trusted-prompt-route-ok official-orchestrator-http-ok official-tool-approve-write-ok official-tool-cancel-no-write-ok official-tab-isolation-ok official-pty-tool-result-ok official-multi-step-second-proposal-ok official-multi-step-cancel-no-write-ok exit-code-status-ok live-osc133-exit-code-ok terminal-paste-bracketed-ok terminal-paste-preserves-text-ok terminal-paste-no-auto-exec-ok terminal-paste-enter-routes-ai-ok terminal-top-paste-ctrl-c-recovery-ok terminal-inline-ai-ok data_root={}",
        page.total,
        page.rows.len(),
        tables.join(","),
        services.paths.root.display()
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;

    fn temp_paths() -> (TempDir, NativePaths) {
        let dir = TempDir::new().unwrap();
        let paths = NativePaths::new(dir.path().to_path_buf());
        (dir, paths)
    }

    #[test]
    fn data_root_is_isolated_from_legacy_omnipd() {
        let (_dir, paths) = temp_paths();
        paths.ensure().unwrap();
        let root = paths.root.to_string_lossy();
        assert!(!root.ends_with(".omnipd"));
        assert!(!root.contains("/.omnipd/"));
        assert_eq!(KEYRING_SERVICE, "omnipanel-native");
        assert!(!UPDATER_ENABLED);
    }

    #[test]
    fn sqlite_fixture_is_backend_paginated() {
        let (_dir, paths) = temp_paths();
        let services = AppServices::open(paths).unwrap();
        let p0 = services
            .query_page(PageQuery {
                limit: 100,
                offset: 0,
            })
            .unwrap();
        assert_eq!(p0.total, 100_000);
        assert_eq!(p0.rows.len(), 100);
        assert_eq!(p0.rows[0].id, 1);
        assert_eq!(p0.rows[99].id, 100);
        let mid = services
            .query_page(PageQuery {
                limit: 100,
                offset: 50_000,
            })
            .unwrap();
        assert_eq!(mid.rows[0].id, 50_001);
        let last = services
            .query_page(PageQuery {
                limit: 100,
                offset: 99_900,
            })
            .unwrap();
        assert_eq!(last.rows.last().unwrap().id, 100_000);
        // The service must not hand the UI a full 100k-row vector.
        assert!(mid.rows.len() <= 100);
    }

    #[test]
    fn query_cancel_flag_is_observed() {
        let (_dir, paths) = temp_paths();
        let services = AppServices::open(paths).unwrap();
        let token = services.table().cancel_token();
        token.cancel();
        let err = services
            .query_page(PageQuery {
                limit: 10,
                offset: 0,
            })
            .unwrap_err();
        assert!(err.to_string().contains("cancelled") || err.to_string().contains("取消"));
    }

    #[test]
    fn vt_parses_plain_output() {
        let mut vt = VtTerminal::new(20, 5);
        vt.advance(b"abc\r\nXYZ");
        let text = vt.snapshot().plain_text();
        assert!(text.contains("abc"), "{text:?}");
        assert!(text.contains("XYZ"), "{text:?}");
    }

    #[cfg(unix)]
    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn local_ssh_fixture_echoes_through_omnipanel_ssh() {
        let (_dir, paths) = temp_paths();
        let mut services = AppServices::open(paths).unwrap();
        let link = services.connect_fixture_ssh(80, 24).await.unwrap();
        link.write(b"echo MVP-SSH-OK\n").unwrap();
        let seen = link
            .wait_output_contains("MVP-SSH-OK", std::time::Duration::from_secs(8))
            .await
            .unwrap();
        assert!(seen, "missing MVP-SSH-OK from real SSH/PTY chain");
        services.disconnect_ssh().await;
    }

    #[test]
    fn vt_handles_backspace_cr_and_cursor_moves() {
        // The PTY/shell turns 0x7f into a backspace echo; the VT grid itself
        // applies BS (0x08) plus erase, which is what the shell typically writes.
        let mut vt = VtTerminal::new(20, 5);
        vt.advance(b"abX\x08 \x08C");
        let snap = vt.snapshot();
        let line0 = snap.lines[0].trim_end();
        assert_eq!(line0, "abC", "{line0:?} text={:?}", snap.plain_text());
        assert_eq!(snap.cursor_col, 3);
        assert_eq!(snap.cursor_row, 0);

        let mut vt = VtTerminal::new(20, 5);
        vt.advance(b"hi\r\n");
        let snap = vt.snapshot();
        assert!(snap.plain_text().contains("hi"), "{:?}", snap.plain_text());
        assert_eq!(snap.cursor_row, 1);
        assert_eq!(snap.cursor_col, 0);

        let mut vt = VtTerminal::new(20, 5);
        vt.advance(b"abcd");
        vt.advance(b"\x1b[D\x1b[D");
        let snap = vt.snapshot();
        assert_eq!(
            snap.cursor_col, 2,
            "left arrow should move cursor: {snap:?}"
        );
        assert!(
            snap.plain_text().contains("abcd"),
            "{:?}",
            snap.plain_text()
        );
    }

    #[cfg(unix)]
    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn local_ssh_fixture_accepts_case_q_ctrl_c_and_editing_keys() {
        let (_dir, paths) = temp_paths();
        let mut services = AppServices::open(paths).unwrap();
        let link = services.connect_fixture_ssh(80, 24).await.unwrap();

        link.write(b"echo MVP-CASE-OK\n").unwrap();
        assert!(
            link.wait_output_contains("MVP-CASE-OK", std::time::Duration::from_secs(8))
                .await
                .unwrap(),
            "missing uppercase MVP-CASE-OK"
        );

        link.write(b"echo abX").unwrap();
        link.write(&[0x7f]).unwrap();
        link.write(b"c\n").unwrap();
        assert!(
            link.wait_output_contains("abc", std::time::Duration::from_secs(8))
                .await
                .unwrap(),
            "backspace should turn abX + c into abc"
        );

        link.write(b"printf 'got:%s\\n' q\n").unwrap();
        assert!(
            link.wait_output_contains("got:q", std::time::Duration::from_secs(8))
                .await
                .unwrap(),
            "literal q should reach the PTY"
        );

        link.write(b"sleep 20\n").unwrap();
        tokio::time::sleep(std::time::Duration::from_millis(400)).await;
        link.write(&[0x03]).unwrap();
        link.write(b"echo INTERRUPTED-OK\n").unwrap();
        assert!(
            link.wait_output_contains("INTERRUPTED-OK", std::time::Duration::from_secs(8))
                .await
                .unwrap(),
            "Ctrl+C should interrupt sleep so the next echo can run"
        );

        services.disconnect_ssh().await;
    }

    #[test]
    fn fixture_lists_tables_and_previews_with_offset() {
        let (_dir, paths) = temp_paths();
        let services = AppServices::open(paths).unwrap();
        let tables = services.list_tables().unwrap();
        assert!(tables.contains(&"items".into()), "{tables:?}");
        assert!(tables.contains(&"meta".into()), "{tables:?}");

        let page = services
            .preview_table(
                "items",
                PageQuery {
                    limit: 50,
                    offset: 50,
                },
            )
            .unwrap();
        assert_eq!(page.total, Some(100_000));
        assert_eq!(page.rows.len(), 50);
        assert_eq!(page.rows[0][0], "51");
        assert!(page.columns.contains(&"id".into()));

        let meta = services
            .preview_table(
                "meta",
                PageQuery {
                    limit: 10,
                    offset: 10,
                },
            )
            .unwrap();
        assert_eq!(meta.total, Some(20));
        assert_eq!(meta.rows.len(), 10);
        assert_eq!(meta.rows[0][0], "k11");
    }

    #[test]
    fn readonly_select_is_wrapped_and_writes_are_rejected() {
        let (_dir, paths) = temp_paths();
        let services = AppServices::open(paths).unwrap();
        let wrapped = wrap_select_with_limit("SELECT id FROM items", 50, 10);
        assert!(wrapped.contains("__omnipanel_wrap__"), "{wrapped}");
        assert!(wrapped.contains("LIMIT 50 OFFSET 10"), "{wrapped}");

        let ok = services
            .execute_readonly(
                "SELECT id, name FROM items WHERE id <= 5",
                PageQuery {
                    limit: 50,
                    offset: 0,
                },
            )
            .unwrap();
        assert_eq!(ok.rows.len(), 5);
        assert_eq!(ok.rows[0][0], "1");

        for sql in [
            "DELETE FROM items",
            "INSERT INTO items (id, name, value, group_name) VALUES (1,'x',1,'g')",
            "UPDATE items SET name='x'",
            "SELECT 1; SELECT 2",
            "PRAGMA journal_mode",
        ] {
            let err = services
                .execute_readonly(
                    sql,
                    PageQuery {
                        limit: 10,
                        offset: 0,
                    },
                )
                .unwrap_err()
                .to_string();
            assert!(
                err.contains("只读")
                    || err.to_ascii_lowercase().contains("select")
                    || err.contains("write")
                    || err.contains("multiple")
                    || err.contains("多条")
                    || err.contains("拒绝"),
                "sql={sql:?} err={err}"
            );
        }
    }

    #[test]
    fn vt_alt_screen_enter_and_leave_restores_primary() {
        let mut vt = VtTerminal::new(20, 6);
        vt.advance(b"PROMPT");
        assert!(!vt.alt_screen());
        vt.advance(b"\x1b[?1049h");
        vt.advance(b"TOP-ALT");
        let alt = vt.snapshot();
        assert!(alt.alt_screen);
        assert!(
            alt.plain_text().contains("TOP-ALT"),
            "{:?}",
            alt.plain_text()
        );
        assert!(
            !alt.plain_text().contains("PROMPT"),
            "{:?}",
            alt.plain_text()
        );
        vt.advance(b"\x1b[?1049l");
        let primary = vt.snapshot();
        assert!(!primary.alt_screen);
        assert!(
            primary.plain_text().contains("PROMPT"),
            "{:?}",
            primary.plain_text()
        );
        assert!(
            !primary.plain_text().contains("TOP-ALT"),
            "{:?}",
            primary.plain_text()
        );
    }

    #[test]
    fn vt_resize_and_cursor_addressing() {
        let mut vt = VtTerminal::new(20, 5);
        vt.advance(b"KEEP");
        vt.resize(40, 8);
        let snap = vt.snapshot();
        assert_eq!(snap.cols, 40);
        assert_eq!(snap.rows, 8);
        assert_eq!(vt.size(), (40, 8));
        assert!(
            snap.plain_text().contains("KEEP"),
            "{:?}",
            snap.plain_text()
        );

        let mut vt = VtTerminal::new(20, 5);
        // CUP to row 3 col 5 (1-based) then write X
        vt.advance(b"\x1b[3;5HX");
        let snap = vt.snapshot();
        assert_eq!(snap.cursor_row, 2, "{snap:?}");
        assert_eq!(snap.cursor_col, 5, "{snap:?}");
        let line = &snap.lines[2];
        assert_eq!(line.chars().nth(4).unwrap(), 'X', "{line:?}");
    }

    #[cfg(unix)]
    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn local_ssh_fixture_reports_stty_size_after_resize() {
        let (_dir, paths) = temp_paths();
        let mut services = AppServices::open(paths).unwrap();
        let link = services.connect_fixture_ssh(80, 24).await.unwrap();
        link.resize(40, 12).unwrap();
        tokio::time::sleep(std::time::Duration::from_millis(200)).await;
        link.write(b"stty size\n").unwrap();
        assert!(
            link.wait_output_contains("12 40", std::time::Duration::from_secs(8))
                .await
                .unwrap(),
            "stty size should report 12 40 after resize"
        );
        services.disconnect_ssh().await;
    }

    #[test]
    fn procps_top_exit_leaves_primary_frame_without_alt_screen() {
        // Desktop round-1 shots: after `q` / Ctrl+C the mvp$ prompt returns
        // but the last top frame stays on screen. A live PTY capture of
        // /usr/bin/top (procps 2:4.0.4-9) with TERM=xterm-256color showed
        // terminfo smcup=\E[?1049h, yet top emitted no CSI ?1049h/l. It
        // draws on the primary buffer (CSI H / CSI 2J) and on exit only
        // moves the cursor to the last row and lets the shell print PS1:
        //   ESC[?1l ESC> ESC[25;1H CR LF ESC[?12l ESC[?25h ESC[K mvp$
        // That leftover is expected primary-buffer behaviour, not a 1049
        // restore defect. Do not force-clear the grid for a cleaner shot.
        let mut vt = VtTerminal::new(80, 25);
        vt.advance(b"mvp$ top\r\n");
        vt.advance(b"\x1b[H\x1b[2J");
        vt.advance(
            b"Tasks: 3 total, 1 running\r\n  PID USER  %CPU  COMMAND\r\n  123 box   1.0  top\r\n",
        );
        assert!(
            !vt.alt_screen(),
            "this top path never enters the alt screen"
        );
        assert!(
            vt.snapshot().plain_text().contains("Tasks:"),
            "{:?}",
            vt.snapshot().plain_text()
        );

        // Exact post-q trailer captured from the host top (row 25 of 25).
        // CSI 25;1H then CR LF scrolls the primary buffer by one row, so the
        // first header line may leave; the rest of the last frame stays.
        vt.advance(b"\x1b[?1l\x1b>\x1b[25;1H\r\n\x1b[?12l\x1b[?25h\x1b[Kmvp$ ");
        let snap = vt.snapshot();
        assert!(!snap.alt_screen);
        let text = snap.plain_text();
        assert!(text.contains("mvp$"), "{text:?}");
        assert!(
            text.contains("PID USER") && text.contains("1.0  top"),
            "last top frame is expected to remain on the primary buffer: {text:?}"
        );
        assert!(
            !text.chars().filter(|c| !c.is_whitespace()).all(|_| false)
                && text
                    .lines()
                    .filter(|l| l.contains("PID USER") || l.contains("mvp$"))
                    .count()
                    >= 2,
            "prompt returns without wiping the remaining frame: {text:?}"
        );
    }

    #[test]
    fn official_sqlite_driver_is_extracted_and_used_by_facade() {
        assert!(
            OFFICIAL_DB_REUSE_STATUS.contains("extracted official 0.8.58 SqliteDriver"),
            "{OFFICIAL_DB_REUSE_STATUS}"
        );
        assert!(OFFICIAL_DB_REUSE_STATUS.contains("official checkout unmodified"));
        assert!(!OFFICIAL_DB_REUSE_STATUS.contains("host/all-engines not enabled") == false);

        let (_dir, paths) = temp_paths();
        let services = AppServices::open(paths).unwrap();
        assert!(
            services
                .table()
                .driver_backend()
                .contains("extracted official 0.8.58 SqliteDriver"),
            "{}",
            services.table().driver_backend()
        );
        let tables = services.list_tables().unwrap();
        assert!(
            tables.contains(&"items".into()) && tables.contains(&"meta".into()),
            "{tables:?}"
        );

        // Driver errors (bad SQL that still passes the read-only gate) are adapted via OmniError.
        let err = services
            .execute_readonly(
                "SELECT nosuch_column FROM items",
                PageQuery {
                    limit: 10,
                    offset: 0,
                },
            )
            .expect_err("unknown column should surface as a database error");
        let msg = err.to_string();
        assert!(
            msg.contains("SQL")
                || msg.contains("查询")
                || msg.contains("失败")
                || msg.contains("no such"),
            "{msg}"
        );
    }
}

/// Extracted official terminal history; dedicated native-only database.
pub mod terminal_history;

pub mod terminal_history_checks;

pub mod terminal_search_checks;

pub mod command_completion;

pub mod terminal_completion_checks;

pub mod terminal_settings;

pub mod terminal_settings_checks;

// Shared JSON representation for explicit isolated acceptance evidence.
pub use serde_json;

pub use app_core::AppCore;
pub use commands::{CommandEntry, CommandMatch, CommandRegistry};
pub use events::{AppEvent, AppEventKind, EventBus, EventSubscription, EventTopic};
pub use modules::{ModuleCategory, ModuleDescriptor, ModuleRegistry};
