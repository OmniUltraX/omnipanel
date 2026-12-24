#[path = "completion_ui.rs"]
mod completion_ui;
#[path = "history_ui.rs"]
mod history_ui;
#[path = "provider_ui.rs"]
mod provider_ui;
#[path = "search_ui.rs"]
mod search_ui;
#[path = "settings_ui.rs"]
mod settings_ui;
#[path = "acceptance_drive.rs"]
mod acceptance_drive;
use gpui_kit::component::{Disableable, Sizable};
use gpui_kit::base::InteractiveElementExt;
use std::collections::HashMap;
use std::sync::Arc;
use std::time::Duration;

use anyhow::Result;
use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::component::table::{DataTable, TableState};
use gpui_kit::component::Theme;
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;
use omnipanel_app_core::ai::{
    AiError, AiEvent, AiProvider, ApprovalDecision, ApprovalOutcome, PassthroughDecision,
    ShellAgentPhase, StreamSession, TerminalInputMode, UnconfiguredProvider, WorkStatus,
    resolve_approved_write, spawn_gui_official_turn,
};
use omnipanel_app_core::{
    AiTimelineTurn, AppServices, CaptureOutcome, ConfirmState, ConnectionKind, ConnectionStore,
    DeliveryGate, FIXTURE_SQLITE_ID, FIXTURE_SSH_ID, InstanceLock, LOCAL_SHELL_ID, NativePaths,
    PageQuery, PtyExecBridge, QUERY_DEFAULT_TIMEOUT, QueryResult, QuerySpec, QueryTaskError,
    RequestId, ShellRunState, SshLink, SshLinkEvent, TabId, TaskKind, VtTerminal, Workspace,
    WorkspaceModule, WorkspaceTabKind, apply_paste_to_line, decide_passthrough_enter_at_pty,
    encode_pty_paste, execute_cancellable, may_login_in_process_fixture, session_tab_title,
    tui_takes_full_pane, visible_paste_text,
};

use crate::icons::NavIcon;
use omnipanel_app_core::session_transport::{
    SessionSpec, connect_session, probe_key, ssh_config,
};
struct HostKeyPending {
    id: TabId,
    generation: u64,
    config: omnipanel_app_core::SshConfig,
    fingerprint: String,
}

use crate::keys::{KeyInput, encode_keystroke};
use crate::paste_route::{
    PasteTarget, clipboard_text_from_item, command_bar_enter_submits, paste_target,
};
use crate::scale;
use crate::shell::{
    dim_scrim, empty_state, error_banner, field_block, loading_line, nav_button, rail_item,
    session_tree_item, status_bar, topbar,
};
use crate::table_delegate::QueryDelegate;
use crate::terminal_document::DocumentBlock;
use crate::terminal_session::TerminalSession;
use crate::terminal_view::{
    TerminalCopyEvent, TerminalInputEvent, TerminalPasteEvent, TerminalResizeEvent,
    TerminalScrollEvent, TerminalView, render_vt_rows_highlighted,
};
use crate::theme;
use crate::workspace_status::{LiveWorkspace, query_source_label, status_left};

pub fn run_gui() -> Result<()> {
    match scale::apply_detected_scale() {
        Some(decision) => eprintln!(
            "omnipanel-native: display scale {} from {} (wrote GPUI_X11_SCALE_FACTOR={})",
            decision.factor, decision.source, decision.wrote_env
        ),
        None => eprintln!(
            "omnipanel-native: display scale not detected; GPUI may use 1.0. If type looks like 8–10px on a 125–200% desktop, start with GPUI_X11_SCALE_FACTOR=1.5 or OMNIPANEL_NATIVE_SCALE=1.5"
        ),
    }
    let paths = NativePaths::from_env();
    paths.ensure()?;
    let lock = match paths.try_lock_instance() {
        Ok(lock) => Some(Arc::new(lock)),
        Err(err) => {
            eprintln!("warning: instance lock: {err:#}");
            None
        }
    };

    let rt = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .thread_name("omnipanel-native-rt")
        .build()?;
    let handle = rt.handle().clone();
    std::thread::Builder::new()
        .name("omnipanel-native-rt-owner".into())
        .spawn(move || {
            rt.block_on(std::future::pending::<()>());
        })?;

    let fixture_mode = omnipanel_app_core::session_transport::fixture_mode();
    let (services, connections) = handle.block_on(
        omnipanel_app_core::session_transport::open_session_runtime(paths, fixture_mode),
    )?;
    let fixture_addr = services.fixture().map(|f| f.addr()).unwrap_or_default();
    let fixture_port = services.fixture().map(|f| f.port);
    if fixture_mode {
        eprintln!(
            "[native-explicit-test-server] endpoint={fixture_addr} synthetic_user=mvp synthetic_password=mvp-test only_for_own_temporary_server=true"
        );
    }
    let tables = if fixture_mode {
        services.list_tables()?
    } else {
        Vec::new()
    };
    let first_table = tables.first().cloned().unwrap_or_default();
    let first_page = if fixture_mode {
        services.preview_table(
            &first_table,
            PageQuery {
                limit: 50,
                offset: 0,
            },
        )?
    } else {
        QueryResult {
            columns: Vec::new(),
            rows: Vec::new(),
            rows_affected: 0,
            total: Some(0),
        }
    };
    eprintln!(
        "[native-session-mode] fixture_mode={fixture_mode} default_transport={} mock_default_off=true",
        if fixture_mode {
            "explicit-test-ssh"
        } else {
            "local-pty"
        }
    );
    let data_root = services.paths.root.clone();
    let shared = Arc::new(tokio::sync::Mutex::new(services));
    let ai_use_mock = std::env::var_os("OMNIPANEL_NATIVE_AI_MOCK").is_some_and(|v| v == "1");
    let appearance_settings = crate::appearance::load(&data_root);
    eprintln!(
        "[native-appearance] theme={} material={} acrylic_intensity={}",
        appearance_settings.theme.as_str(),
        appearance_settings.material.as_str(),
        appearance_settings.intensity.as_str(),
    );

    gpui_kit::application().run(move |cx| {
        gpui_kit::init(cx);
        cx.on_window_closed(|cx, _| {
            if cx.windows().is_empty() { cx.quit(); }
        }).detach();
        crate::appearance::apply_runtime(appearance_settings, cx);
        let t = Theme::global(cx);
        eprintln!("[terminal-menu-theme] keyboard_and_hover_accent={:?} foreground={:?}", t.tokens.accent, t.accent_foreground);
        eprintln!("[terminal-theme] authoritative_paint_matches_blue={} legacy_matches_blue={} primary_hit_height_px=24 radius_px=3 rem_px={:?}",
            t.tokens.button_primary.color == theme::accent().into(),
            t.colors.button_primary == theme::accent().into(), t.font_size);

        let state = GuiBootstrap {
            runtime: handle.clone(),
            bridge: omnipanel_ui::UiBridge::new_with_runtime(Some(handle.clone())),
            services: shared.clone(),
            fixture_addr: fixture_addr.clone(),
            fixture_port,
            tables: tables.clone(),
            first_table: first_table.clone(),
            first_page,
            lock: lock.clone(),
            data_root: data_root.clone(),
            connections,
            ai_use_mock,
            fixture_db: data_root.join("fixtures").join("mvp-100k.sqlite"),
            appearance: appearance_settings,
        };
        // WINDOW_W/H are preferences, not a minimum desktop size. In round14
        // the requested 1280x800 logical client exceeded the scaled X11 display
        // (and its server titlebar/taskbar); the footer was outside the screen.
        let visible = cx
            .primary_display()
            .map(|d| d.visible_bounds())
            .unwrap_or(Bounds::new(
                point(px(0.), px(0.)),
                size(px(theme::WINDOW_W), px(theme::WINDOW_H)),
            ));
        let fit = crate::window_layout::window_fit(visible.size);
        let initial = fit.initial;
        let bounds = Bounds::new(visible.origin + point(px(8.), px(8.)), initial);
        eprintln!("[window-fit] display_visible={visible:?} initial_client={initial:?} effective_min={:?} available_client={:?} minimum_units=logical_viewport policy=fit_to_desktop", fit.minimum, fit.available);
        let options = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(bounds)),
            window_min_size: Some(fit.minimum),
            titlebar: Some(TitlebarOptions {
                title: Some(crate::titlebar::WINDOW_TITLE.into()),
                appears_transparent: true,
                ..Default::default()
            }),
            window_decorations: Some(WindowDecorations::Client),
            window_background: WindowBackgroundAppearance::Transparent,
            app_owns_titlebar_drag: true,
            ..Default::default()
        };
        // gpui-kit 1.0 (gpui 0.3.0): open_window is async and returns a Task.
        gpui_kit::open_window(options, cx, move |window, cx| {
            eprintln!(
                "omnipanel-native: window.scale_factor={}",
                window.scale_factor()
            );
            eprintln!("[native-titlebar] requested=Client actual={:?} controls={:?}", window.window_decorations(), window.window_controls());
            let view = cx.new(|cx| NativeApp::new(state, window, cx));
            let owner = view.downgrade();
            window.on_window_should_close(cx, move |_, cx| {
                let _ = owner.update(cx, |this, cx| this.shutdown_sessions(cx));
                true
            });
            view
        })
        .detach_and_log_err(cx);
    });
    Ok(())
}

struct GuiBootstrap {
    runtime: tokio::runtime::Handle,
    bridge: omnipanel_ui::UiBridge,
    services: Arc<tokio::sync::Mutex<AppServices>>,
    fixture_addr: String,
    fixture_port: Option<u16>,
    tables: Vec<String>,
    first_table: String,
    first_page: QueryResult,
    lock: Option<Arc<InstanceLock>>,
    data_root: std::path::PathBuf,
    connections: ConnectionStore,
    ai_use_mock: bool,
    fixture_db: std::path::PathBuf,
    appearance: crate::appearance::AppearanceSettings,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum ModuleKind {
    Terminal,
    Database,
}

impl From<ModuleKind> for WorkspaceModule {
    fn from(value: ModuleKind) -> Self {
        match value {
            ModuleKind::Terminal => WorkspaceModule::Terminal,
            ModuleKind::Database => WorkspaceModule::Database,
        }
    }
}

struct DbTabState {
    offset: u32,
    total: Option<u64>,
    sql: String,
    label: String,
}

struct NativeApp {
    shell_focus: FocusHandle,
    runtime: tokio::runtime::Handle,
    /// Tokio → GPUI 主线程的按帧合并通知桥（终端输出等后台事件经此唤醒）。
    bridge: omnipanel_ui::UiBridge,
    services: Arc<tokio::sync::Mutex<AppServices>>,
    terminal: Entity<TerminalView>,
    table: Entity<TableState<QueryDelegate>>,
    query_input: Entity<InputState>,
    command_input: Entity<InputState>,
    history: history_ui::HistoryUiState,
    search: search_ui::SearchUiState,
    completion: completion_ui::CompletionUiState,
    settings: settings_ui::SettingsUiState,
    provider_settings: provider_ui::ProviderUiState,
    typography: crate::terminal_typography::TerminalTypography,
    add_name_input: Entity<InputState>,
    add_port_input: Entity<InputState>,
    add_user_input: Entity<InputState>,
    add_host_input: Entity<InputState>,
    secret_input: Entity<InputState>,
    passphrase_input: Entity<InputState>,
    add_auth_key: bool,
    auth_dialog_tab: Option<TabId>,
    hostkey_pending: Option<HostKeyPending>,
    start_local_pending: bool,
    workspace: Workspace,
    sessions: HashMap<TabId, TerminalSession>,
    db_state: HashMap<TabId, DbTabState>,
    connections: ConnectionStore,
    selected_connection: String,
    status: SharedString,
    error: Option<SharedString>,
    offset: u32,
    limit: u32,
    total: Option<u64>,
    fixture_addr: String,
    fixture_port: Option<u16>,
    subscribed: bool,
    module: ModuleKind,
    tables: Vec<String>,
    current_table: String,
    query_mode: bool,
    query_sql: String,
    query_label: String,
    view_cols: u16,
    view_rows: u16,
    data_root: std::path::PathBuf,
    ai_use_mock: bool,
    pty_bridge: std::sync::Arc<PtyExecBridge>,
    next_user_conn: u32,
    tasks: DeliveryGate,
    fixture_db: std::path::PathBuf,
    pending_query: Option<(TabId, RequestId, Result<QueryResult, String>)>,
    query_status: SharedString,
    add_dialog_open: bool,
    ai_debug_open: bool,
    last_status_bounds: Option<Bounds<Pixels>>,
    sessions_expanded: bool,
    tree_focus: FocusHandle,
    document_drag_task: Option<Task<()>>,
    toolbar_menu_open: bool,
    appearance: crate::appearance::AppearanceSettings,
    effective_material: omnipanel_ui::tokens::MaterialMode,
    _lock: Option<Arc<InstanceLock>>,
}

impl NativeApp {
    fn new(boot: GuiBootstrap, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let initial_id = if boot.fixture_port.is_some() {
            FIXTURE_SSH_ID
        } else {
            LOCAL_SHELL_ID
        };
        let mut workspace = Workspace::with_startup_terminal(initial_id);
        let first_term = workspace.active_id().expect("startup terminal");
        workspace.set_terminal_title(
            first_term,
            if boot.fixture_port.is_some() {
                "SSH 测试会话"
            } else {
                "本地终端"
            },
        );
        let mut sessions = HashMap::new();
        sessions.insert(first_term, TerminalSession::new(initial_id, 100, 28));
        sessions.get_mut(&first_term).unwrap().history_session_id =
            omnipanel_app_core::terminal_history::main_history_session(initial_id);
        let snap = sessions[&first_term].vt.snapshot();
        let terminal = cx.new(|cx| TerminalView::new(snap, cx));
        let total = boot.first_page.total;
        let table = cx.new(|cx| TableState::new(QueryDelegate::new(boot.first_page), window, cx));
        let query_input = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder("只读 SELECT，仅夹具库")
                .default_value("SELECT id, name, value, group_name FROM items WHERE id <= 100")
        });
        let command_input = cx.new(|cx| {
            InputState::new(window, cx).placeholder("Shell命令；# 或 /agent 明确请求AI；Enter提交")
        });
        let add_name_input = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder("名称")
                .default_value("SSH")
        });
        let add_port_input = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder("端口")
                .default_value("22")
        });
        let add_user_input = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder("用户")
                .default_value("")
        });
        let add_host_input =
            cx.new(|cx| InputState::new(window, cx).placeholder("hostname / IP（不自动连接）"));
        let secret_input = cx.new(|cx| {
            let mut value = InputState::new(window, cx).placeholder("仅本次内存使用，不保存");
            value.set_masked(true, window, cx);
            value
        });
        let passphrase_input = cx.new(|cx| {
            let mut value = InputState::new(window, cx).placeholder("可选，私钥口令仅本次内存使用");
            value.set_masked(true, window, cx);
            value
        });
        let history = history_ui::HistoryUiState::new(&boot.data_root, window, cx);
        let search = search_ui::SearchUiState::new(window, cx);
        terminal.focus_handle(cx).focus(window, cx);
        let provider_settings = provider_ui::ProviderUiState::new(&boot.data_root, window, cx);
        let mut settings = settings_ui::SettingsUiState::new(&boot.data_root, window, cx);
        let typography =
            crate::terminal_typography::TerminalTypography::resolve(&settings.applied, cx, false)
                .expect("terminal typography");
        if !typography
            .family
            .eq_ignore_ascii_case(&settings.applied.font_family)
        {
            settings.error = Some(format!(
                "保存字体 {} 当前未安装；明确回退到 {}，不会自动改写保存值。",
                settings.applied.font_family, typography.family
            ));
        }
        let mut completion = completion_ui::CompletionUiState::new();
        match omnipanel_app_core::terminal_settings::effective_scope(
            settings.applied.completion_root.as_deref(),
            settings.env.as_deref(),
        ) {
            Ok(scope) => completion.scope = scope,
            Err(e) => {
                completion.scope = None;
                settings.error = Some(e);
            }
        }
        let scrollback = settings.applied.scrollback_lines as usize;
        sessions
            .get_mut(&first_term)
            .unwrap()
            .vt
            .set_history_limit(scrollback);
        terminal.update(cx, |v, cx| {
            v.set_typography(typography.clone(), cx);
            v.set_cursor_prefs(settings.applied.cursor_style, settings.applied.cursor_blink, cx);
            v.set_copy_on_select(settings.applied.copy_on_select);
        });
        let status = format!("就绪 · {}", boot.fixture_addr);
        let mut this = Self {
            shell_focus: cx.focus_handle(),
            runtime: boot.runtime,
            bridge: boot.bridge,
            services: boot.services,
            terminal,
            table,
            query_input,
            command_input,
            history,
            search,
            completion,
            settings,
            provider_settings,
            typography,
            add_name_input,
            add_port_input,
            add_user_input,
            add_host_input,
            secret_input,
            passphrase_input,
            add_auth_key: false,
            auth_dialog_tab: None,
            hostkey_pending: None,
            start_local_pending: boot.fixture_port.is_none(),
            workspace,
            sessions,
            db_state: HashMap::new(),
            connections: boot.connections,
            selected_connection: initial_id.into(),
            status: status.into(),
            error: None,
            offset: 0,
            limit: 50,
            total,
            fixture_addr: boot.fixture_addr,
            fixture_port: boot.fixture_port,
            subscribed: false,
            module: ModuleKind::Terminal,
            tables: boot.tables,
            current_table: boot.first_table,
            query_mode: false,
            query_sql: String::new(),
            query_label: "查询结果".into(),
            view_cols: 100,
            view_rows: 28,
            data_root: boot.data_root,
            ai_use_mock: boot.ai_use_mock,
            pty_bridge: std::sync::Arc::new(PtyExecBridge::new()),
            next_user_conn: 1,
            tasks: DeliveryGate::new(),
            fixture_db: boot.fixture_db,
            pending_query: None,
            query_status: SharedString::default(),
            add_dialog_open: false,
            ai_debug_open: false,
            last_status_bounds: None,
            sessions_expanded: true,
            tree_focus: cx.focus_handle(),
            document_drag_task: None,
            toolbar_menu_open: false,
            appearance: boot.appearance,
            effective_material: boot.appearance.material,
            _lock: boot.lock,
        };
        // Covers platform/native destruction as well as our own titlebar.
        // should_close is a veto hook, not a guaranteed lifecycle notification.
        // Retain no view strongly and never touch another window's sessions.
        let owner = cx.entity().downgrade();
        let window_id = window.window_handle().window_id();
        cx.on_window_closed(move |cx, closed_id| {
            if closed_id == window_id {
                eprintln!("[native-window-closed] id={closed_id:?} cleanup_sessions=true");
                let _ = owner.update(cx, |this, cx| this.shutdown_sessions(cx));
            }
        }).detach();
        this.start_acceptance_drive(window, cx);
        this
    }

    fn active_id(&self) -> Option<TabId> {
        self.workspace.active_id()
    }

    fn term(&self) -> Option<&TerminalSession> {
        self.active_id().and_then(|id| self.sessions.get(&id))
    }

    fn term_mut(&mut self) -> Option<&mut TerminalSession> {
        let id = self.active_id()?;
        self.sessions.get_mut(&id)
    }

    fn showing_terminal(&self) -> bool {
        matches!(
            self.workspace.active().map(|t| &t.kind),
            Some(WorkspaceTabKind::Terminal { .. })
        )
    }

    /// Live only when a session bound to *this* connection is connected.
    fn connection_is_live(&self, connection_id: &str) -> bool {
        self.sessions
            .values()
            .any(|s| s.connection_id == connection_id && s.connected())
    }
}

impl NativeApp {
    fn ensure_subscribed(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.subscribed {
            return;
        }
        self.subscribed = true;
        let terminal = self.terminal.clone();
        cx.subscribe(&terminal, |this, _, _: &TerminalCopyEvent, cx| {
            this.copy_terminal_selection(cx);
        })
        .detach();
        cx.subscribe(&terminal, |this, _view, event: &TerminalInputEvent, cx| {
            this.handle_terminal_input(&event.0, cx);
        })
        .detach();
        cx.subscribe(&terminal, |this, _view, event: &TerminalResizeEvent, cx| {
            this.apply_resize(event.cols, event.rows, cx);
        })
        .detach();
        cx.subscribe(&terminal, |this, _view, event: &TerminalScrollEvent, cx| {
            this.apply_scroll(event, cx);
        })
        .detach();
        cx.subscribe_in(
            &terminal,
            window,
            |this, _view, event: &TerminalPasteEvent, window, cx| {
                if event.0.is_empty() {
                    this.request_paste(window, cx);
                } else {
                    this.apply_paste_text(&event.0, window, cx);
                }
            },
        )
        .detach();
        self.subscribe_history(window, cx);
        self.subscribe_search(window, cx);
        self.subscribe_completion(window, cx);
        let command_input = self.command_input.clone();
        cx.subscribe_in(
            &command_input,
            window,
            |this, _input, event: &InputEvent, window, cx| {
                if matches!(event, InputEvent::Change) {
                    let value = this.command_input.read(cx).value().to_string();
                    if let Some(s) = this.term_mut() {
                        s.history_browse.edit(&value);
                        s.command_draft = value;
                    }
                    this.refresh_completion(cx);
                }
                if matches!(event, InputEvent::Change)
                    && std::env::var_os("OMNIPANEL_NATIVE_FIXTURE_INPUT_TRACE").is_some()
                {
                    this.audit_input(
                        "command-editor-change",
                        &this.command_input.read(cx).value(),
                        None,
                    );
                    if let Some(clipboard) = this.clipboard_text_sync(cx) {
                        this.audit_input("clipboard-at-editor-change", &clipboard, None);
                    }
                }
                if let InputEvent::PressEnter { shift, .. } = event {
                    if command_bar_enter_submits(*shift)
                        && this.term().map(|s| s.input_mode) == Some(TerminalInputMode::External)
                    {
                        this.submit_command_bar(window, cx);
                    }
                }
            },
        )
        .detach();
        if self.start_local_pending {
            self.start_local_pending = false;
            self.connect(window, cx);
        }
    }

    fn clipboard_text_sync(&self, cx: &App) -> Option<String> {
        let clip = cx
            .read_from_clipboard()
            .and_then(|item| clipboard_text_from_item(item.text().as_deref()));
        if clip.is_some() {
            return clip;
        }
        // X11/Wayland primary selection is not exposed on Windows gpui-kit.
        #[cfg(unix)]
        {
            return cx
                .read_from_primary()
                .and_then(|item| clipboard_text_from_item(item.text().as_deref()));
        }
        #[cfg(not(unix))]
        {
            None
        }
    }

    fn request_paste(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(text) = self.clipboard_text_sync(cx) {
            self.apply_paste_text(&text, window, cx);
            return;
        }
        self.status = "正在读取系统剪贴板…".into();
        cx.notify();
        let read = cx.read_from_clipboard_async();
        cx.spawn(async move |this, cx| {
            let text = match read.await {
                Ok(Some(item)) => clipboard_text_from_item(item.text().as_deref()),
                Ok(None) => None,
                Err(err) => {
                    let _ = this.update_in(cx, |this, _, cx| {
                        this.status = format!("读取剪贴板失败: {err}").into();
                        cx.notify();
                    });
                    return;
                }
            };
            let _ = this.update_in(cx, |this, window, cx| match text {
                Some(text) => this.apply_paste_text(&text, window, cx),
                None => {
                    this.status =
                        "系统剪贴板没有可用文本（确认焦点在本窗口，并从系统剪贴板复制后再试）。"
                            .into();
                    cx.notify();
                }
            });
        })
        .detach();
    }

    fn copy_terminal_selection(&mut self, cx: &mut Context<Self>) {
        self.copy_terminal_selection_to_clipboard(cx, true);
    }

    fn copy_terminal_selection_to_clipboard(&mut self, cx: &mut Context<Self>, notice: bool) -> bool {
        let text = if self.terminal.read(cx).full_screen {
            None
        } else {
            self.term()
                .and_then(|s| s.document.selection.borrow().text())
        };
        if let Some(text) = text {
            cx.write_to_clipboard(ClipboardItem::new_string(text));
            if notice {
                self.terminal.update(cx, |t, cx| {
                    t.set_notice("已复制终端选区");
                    cx.notify();
                });
            }
            true
        } else {
            self.terminal.update(cx, |t, cx| t.copy_selection_to_clipboard(cx, notice))
        }
    }

    pub(super) fn maybe_copy_on_select(&mut self, cx: &mut Context<Self>) -> bool {
        if self.settings.applied.copy_on_select {
            self.copy_terminal_selection_to_clipboard(cx, false)
        } else {
            false
        }
    }

    #[cfg(test)]
    pub(crate) fn copy_terminal_selection_for_test(&mut self, cx: &mut Context<Self>) {
        self.copy_terminal_selection(cx);
    }

    fn paste_from_clipboard(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.request_paste(window, cx);
        self.restore_terminal_key_focus(window, cx);
    }

    /// After toolbar / card / tab clicks, put key focus back on the 直通
    /// terminal (or the command-bar input). Toolbar buttons and the AI card
    /// must not swallow Ctrl+C / `q`.
    fn restore_terminal_key_focus(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.search.query_focused(window, cx) {
            return;
        }
        if self.provider_settings.open
            || self.settings.open
            || self.history.open
            || self.add_dialog_open
            || self.auth_dialog_tab.is_some()
            || self.hostkey_pending.is_some()
            || !self.showing_terminal()
        {
            return;
        }
        if self.term().map(|s| s.input_mode) == Some(TerminalInputMode::External)
            && !self
                .term()
                .is_some_and(|s| s.alt_screen || s.prompt.blocks_nl_ai())
        {
            self.command_input
                .read(cx)
                .focus_handle(cx)
                .focus(window, cx);
            return;
        }
        if self.term().is_some_and(|s| s.connected()) {
            self.terminal.focus_handle(cx).focus(window, cx);
        } else {
            // Empty/disconnected pane does not draw TerminalView; focus the
            // actual root so global entry shortcuts still have an event path.
            self.shell_focus.focus(window, cx);
        }
    }

    fn typing_in_text_field(&self, window: &Window, cx: &App) -> bool {
        if self.provider_settings.open
            || self.settings.open
            || self.history.open
            || self.add_dialog_open
            || self.auth_dialog_tab.is_some()
            || self.hostkey_pending.is_some()
        {
            return true;
        }
        self.command_input
            .read(cx)
            .focus_handle(cx)
            .is_focused(window)
            || self
                .query_input
                .read(cx)
                .focus_handle(cx)
                .is_focused(window)
            || self.search.query_focused(window, cx)
    }

    /// Fallback when a toolbar / card / rail control holds key focus.
    /// TerminalView already handles keys when it is focused and stops
    /// propagation, so this must not double-write.
    fn forward_unfocused_terminal_keys(
        &mut self,
        event: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.toolbar_menu_open || self.typing_in_text_field(window, cx) {
            return;
        }
        if self.terminal.read(cx).focus.is_focused(window) {
            return;
        }
        if !self.showing_terminal() {
            return;
        }
        let ks = &event.keystroke;
        if ks.modifiers.control && ks.modifiers.shift && ks.key.eq_ignore_ascii_case("c") {
            self.copy_terminal_selection(cx);
            cx.stop_propagation();
            return;
        }
        if crate::keys::is_terminal_paste_key(
            ks.key.as_str(),
            ks.key_char.as_deref(),
            ks.modifiers.control,
            ks.modifiers.alt,
            ks.modifiers.shift,
        ) {
            self.paste_from_clipboard(window, cx);
            cx.stop_propagation();
            return;
        }
        let Some(bytes) = encode_keystroke(KeyInput {
            key: ks.key.as_str(),
            key_char: ks.key_char.as_deref(),
            control: ks.modifiers.control,
            alt: ks.modifiers.alt,
            shift: ks.modifiers.shift,
        }) else {
            return;
        };
        self.handle_terminal_input(&bytes, cx);
        self.restore_terminal_key_focus(window, cx);
        cx.stop_propagation();
    }

    /// Route clipboard text by the current official input mode.
    /// 命令栏: insert into the bottom input (never auto-submits, never writes PTY).
    /// 直通: write to the PTY; bracketed newlines are not 直通 Enter / AI.
    fn apply_paste_text(&mut self, text: &str, window: &mut Window, cx: &mut Context<Self>) {
        if self.provider_settings.open
            || self.settings.open
            || self.history.open
            || self.add_dialog_open
            || self.auth_dialog_tab.is_some()
            || self.hostkey_pending.is_some()
        {
            return;
        }
        if self.search.query_focused(window, cx) {
            let insert = text.replace('\n', " ").replace('\r', " ");
            self.search.query.update(cx, |input, cx| {
                input.insert(insert, window, cx);
            });
            cx.notify();
            return;
        }
        self.audit_input("clipboard-dispatch", text, None);
        if text.is_empty() {
            self.status = "剪贴板为空，没有可粘贴的文本。".into();
            cx.notify();
            return;
        }
        let Some(id) = self.active_id() else {
            return;
        };
        let Some(sess) = self.sessions.get(&id) else {
            return;
        };
        if paste_target(sess.input_mode) == PasteTarget::CommandBar {
            let insert = text.replace('\n', " ").replace('\r', " ");
            self.audit_input(
                "command-before-insert",
                &self.command_input.read(cx).value(),
                None,
            );
            self.command_input.update(cx, |input, cx| {
                input.insert(insert.clone(), window, cx);
            });
            self.audit_input(
                "command-after-insert",
                &self.command_input.read(cx).value(),
                None,
            );
            self.status = "已粘贴到命令栏（不会自动提交；Enter 或「发送」才会进入确认）。".into();
            self.restore_terminal_key_focus(window, cx);
            cx.notify();
            return;
        }
        if sess.ssh.is_none() {
            self.error = Some("尚未连接终端".into());
            cx.notify();
            return;
        }
        let alt = sess.alt_screen;
        let busy_tui = alt || sess.prompt.blocks_nl_ai();
        let bracketed = sess.vt.bracketed_paste();
        // In a TUI / running command, a raw CR from a multi-line clipboard
        // must not sit in the TTY queue and execute as a shell command once
        // the TUI exits. Bracketed paste already wraps CRs; without it,
        // flatten newlines to spaces.
        let paste_text = if busy_tui && !bracketed {
            visible_paste_text(text).replace('\n', " ")
        } else {
            text.to_string()
        };
        if self.fixture_port.is_some() && paste_text.contains("夹具命令") {
            eprintln!(
                "[fixture-paste] tab={id} chars={} exact_standalone={}",
                paste_text.chars().count(),
                paste_text == "请连续执行两条夹具命令"
            );
        }
        let bytes = encode_pty_paste(&paste_text, bracketed);
        if let Some(sess) = self.sessions.get_mut(&id) {
            sess.typed_line = apply_paste_to_line(&sess.typed_line, &paste_text);
            sess.utf8_buf.clear();
            if let Some(link) = &sess.ssh {
                if let Err(err) = link.write(&bytes) {
                    self.error = Some(format!("粘贴到终端失败: {err:#}").into());
                }
            }
        }
        self.status = if bracketed {
            "已粘贴到终端（bracketed paste，换行不会自动执行或触发 AI）。".into()
        } else {
            "已粘贴到终端（当前未开启 bracketed paste）。".into()
        };
        self.terminal.update(cx, |term, cx| {
            term.set_notice("已粘贴");
            cx.notify();
        });
        self.restore_terminal_key_focus(window, cx);
        cx.notify();
    }

    fn handle_terminal_input(&mut self, bytes: &[u8], cx: &mut Context<Self>) {
        if self.provider_settings.open
            || self.settings.open
            || self.history.open
            || self.add_dialog_open
            || self.auth_dialog_tab.is_some()
            || self.hostkey_pending.is_some()
        {
            return;
        }
        if let Some(sess) = self.term() {
            sess.document.selection.borrow_mut().clear();
        }
        let Some(id) = self.active_id() else {
            return;
        };
        let Some(sess) = self.sessions.get(&id) else {
            return;
        };
        if sess.alt_screen || sess.prompt.blocks_nl_ai() {
            // Foreground TUI owns its entire keyboard, including q, arrows and
            // Enter, in either input mode. Do NOT classify or accumulate a
            // pretend shell line here. Busy/unknown can never auto-route AI.
            if bytes == b"q" || bytes == b"\r" || bytes == b"\x03" {
                eprintln!(
                    "[foreground-key] tab={id} key={} mode={:?} state={:?} alt={}",
                    if bytes == b"q" {
                        "q"
                    } else if bytes == b"\r" {
                        "enter"
                    } else {
                        "ctrl-c"
                    },
                    sess.input_mode,
                    sess.prompt.state,
                    sess.alt_screen
                );
            }
            if let Some(sess) = self.sessions.get_mut(&id) {
                sess.reset_line_buffer();
                if let Some(link) = &sess.ssh {
                    if let Err(err) = link.write(bytes) {
                        self.error = Some(format!("写入终端失败: {err:#}").into());
                    }
                }
            }
            cx.notify();
            return;
        }
        if sess.input_mode == TerminalInputMode::External {
            // Typable keys stay in the bottom bar. Ctrl+C (0x03) must still
            // reach the PTY so a running TUI or sleep can be interrupted.
            let only_int = !bytes.is_empty() && bytes.iter().all(|&b| b == 0x03);
            if only_int {
                if let Some(sess) = self.sessions.get_mut(&id) {
                    sess.reset_line_buffer();
                    if let Some(link) = &sess.ssh {
                        if let Err(err) = link.write(&[0x03]) {
                            self.error = Some(format!("写入终端失败: {err:#}").into());
                        }
                    }
                }
                cx.notify();
                return;
            }
            self.status =
                "当前是命令栏模式，请在底部命令栏输入；点「直通」可把按键交给 PTY。".into();
            cx.notify();
            return;
        }
        if sess.ssh.is_none() {
            self.error = Some("尚未连接终端".into());
            cx.notify();
            return;
        }
        if bytes == b"\x0c" {
            // Readline redraw leaves the real typed line intact.
            if let Some(link) = sess.ssh.as_ref() {
                let _ = link.write(bytes);
            }
            return;
        }
        if bytes.starts_with(b"\x1b")
            || matches!(bytes, b"\x15" | b"\x0b" | b"\x17" | b"\x01" | b"\x05")
        {
            // CSI/history/cursor edits belong to Readline. Never treat escape
            // suffixes or Ctrl+U itself as Chinese intent. The next real PTY
            // echo repopulates the line from the trusted prompt.
            if let Some(sess) = self.sessions.get_mut(&id) {
                sess.reset_line_buffer();
                if let Some(link) = &sess.ssh {
                    if let Err(err) = link.write(bytes) {
                        self.error = Some(format!("写入终端失败: {err:#}").into());
                    }
                }
            }
            cx.notify();
            return;
        }
        let alt_screen = sess.alt_screen;
        let prompt_plain = sess.vt.snapshot().plain_text();
        let agent_busy = matches!(
            sess.agent_phase,
            ShellAgentPhase::Streaming | ShellAgentPhase::Executing
        );
        let awaiting = sess.pending.is_some();
        let mut out = Vec::new();
        let mut route_query: Option<String> = None;
        let mut approve = false;
        let mut submitted_history = Vec::new();
        let mut wrote = false;
        if let Some(sess) = self.sessions.get_mut(&id) {
            for &b in bytes {
                if b == b'\r' || b == b'\n' {
                    let decision = decide_passthrough_enter_at_pty(
                        &sess.prompt,
                        alt_screen,
                        &prompt_plain,
                        &sess.typed_line,
                        sess.utf8_buf.is_empty(),
                        agent_busy,
                        awaiting,
                    );
                    match decision {
                        PassthroughDecision::Passthrough => {
                            if sess.prompt.state == ShellRunState::Idle && !agent_busy && !awaiting
                            {
                                let command = omnipanel_app_core::input_line_at_pty(
                                    &sess.prompt,
                                    &prompt_plain,
                                    &sess.typed_line,
                                )
                                .into_owned();
                                if !command.is_empty() {
                                    submitted_history.push(command);
                                }
                            }
                            if !sess.typed_line.trim().is_empty() {
                                sess.prompt.on_user_submit(&sess.typed_line);
                            }
                            out.push(b);
                            sess.reset_line_buffer();
                        }
                        PassthroughDecision::RouteAi { query } => {
                            // Ctrl+U: kill the visible shell line before start_ai
                            // so bash does not execute the pasted NL prompt.
                            out.push(0x15);
                            route_query = Some(query);
                            sess.reset_line_buffer();
                        }
                        PassthroughDecision::ApprovePending => {
                            approve = true;
                            sess.reset_line_buffer();
                        }
                    }
                    continue;
                }
                if b == 0x03 {
                    sess.reset_line_buffer();
                    out.push(b);
                    continue;
                }
                if b == 0x7f || b == 0x08 {
                    sess.typed_line.pop();
                    sess.utf8_buf.clear();
                    out.push(b);
                    continue;
                }
                sess.utf8_buf.push(b);
                if let Ok(s) = std::str::from_utf8(&sess.utf8_buf) {
                    sess.typed_line.push_str(s);
                    sess.utf8_buf.clear();
                } else if sess.utf8_buf.len() >= 4 {
                    sess.utf8_buf.clear();
                }
                out.push(b);
            }
            if !out.is_empty() {
                if let Some(link) = &sess.ssh {
                    if let Err(err) = link.write(&out) {
                        self.error = Some(format!("写入终端失败: {err:#}").into());
                    } else {
                        wrote = true;
                    }
                }
            }
        }
        if wrote {
            for command in submitted_history {
                self.record_history(id, &command);
            }
        }
        if approve {
            self.apply_approval(id, ApprovalDecision::Approve, cx);
        }
        if let Some(query) = route_query {
            self.audit_input("interactive-enter-route", &query, None);
            self.start_ai(id, query, cx);
        }
        cx.notify();
    }

    fn push_terminal_snapshot(&mut self, cx: &mut Context<Self>) {
        // Follow-tail would overwrite find-bar jump-to-match (GPUI consumes
        // scroll_to_bottom on the next prepaint, after we have set_offset).
        let follow_bottom = !self.search.open;
        let Some(sess) = self.term_mut() else {
            return;
        };
        if follow_bottom
            && (sess.document_scroll.offset().y + sess.document_scroll.max_offset().y).abs()
                < px(24.)
        {
            sess.document_scroll.scroll_to_bottom();
        }
        let full_screen = tui_takes_full_pane(sess.alt_screen, sess.prompt.blocks_nl_ai());
        let snap = if full_screen {
            sess.vt.snapshot()
        } else {
            sess.document
                .live(&sess.vt.document_snapshot_from(sess.document.live_start()))
        };
        sess.alt_screen = snap.alt_screen;
        let selection = (!full_screen).then(|| sess.document.selection.clone());
        let search_cells = if self.search.open && !full_screen {
            self.current_search_cells("live")
        } else {
            Vec::new()
        };
        self.terminal.update(cx, |term, cx| {
            term.full_screen = full_screen;
            term.document_selection = selection;
            term.search_cells = search_cells;
            term.apply_snapshot(snap);
            cx.notify();
        });
    }

    fn apply_scroll(&mut self, event: &TerminalScrollEvent, cx: &mut Context<Self>) {
        if let Some(sess) = self.term_mut() {
            if event.to_bottom {
                sess.vt.scroll_to_bottom();
            } else {
                sess.vt.scroll_delta(event.delta);
            }
        }
        self.push_terminal_snapshot(cx);
        cx.notify();
    }

    fn apply_resize(&mut self, cols: usize, rows: usize, cx: &mut Context<Self>) {
        let cols = cols.clamp(20, 400) as u16;
        let rows = rows.clamp(6, 200) as u16;
        self.view_cols = cols;
        self.view_rows = rows;
        let Some(sess) = self.term_mut() else {
            return;
        };
        if cols == sess.term_cols && rows == sess.term_rows {
            return;
        }
        sess.term_cols = cols;
        sess.term_rows = rows;
        if !sess.alt_screen && !sess.prompt.blocks_nl_ai() {
            sess.document.freeze(&sess.vt.document_snapshot());
        }
        sess.vt.resize(cols as usize, rows as usize);
        if !sess.alt_screen && !sess.prompt.blocks_nl_ai() {
            sess.document.reanchor(&sess.vt.document_snapshot());
        }
        if let Some(link) = &sess.ssh {
            if let Err(err) = link.resize(cols, rows) {
                self.error = Some(format!("PTY resize 失败: {err:#}").into());
            }
        }
        self.push_terminal_snapshot(cx);
        cx.notify();
    }

    fn sync_view_size_to(&mut self, id: TabId) {
        if let Some(sess) = self.sessions.get_mut(&id) {
            if sess.term_cols != self.view_cols || sess.term_rows != self.view_rows {
                sess.term_cols = self.view_cols;
                sess.term_rows = self.view_rows;
                if !sess.alt_screen && !sess.prompt.blocks_nl_ai() {
                    sess.document.freeze(&sess.vt.document_snapshot());
                }
                sess.vt
                    .resize(self.view_cols as usize, self.view_rows as usize);
                if !sess.alt_screen && !sess.prompt.blocks_nl_ai() {
                    sess.document.reanchor(&sess.vt.document_snapshot());
                }
                if let Some(link) = &sess.ssh {
                    let _ = link.resize(self.view_cols, self.view_rows);
                }
            }
        }
    }

    fn flush_db_tab(&mut self) {
        if let Some(tab) = self.workspace.active() {
            if matches!(
                tab.kind,
                WorkspaceTabKind::Table { .. } | WorkspaceTabKind::Query { .. }
            ) {
                let id = tab.id;
                self.db_state.insert(
                    id,
                    DbTabState {
                        offset: self.offset,
                        total: self.total,
                        sql: self.query_sql.clone(),
                        label: self.query_label.clone(),
                    },
                );
            }
        }
    }

    fn load_db_tab(&mut self, id: TabId) {
        if let Some(st) = self.db_state.get(&id) {
            self.offset = st.offset;
            self.total = st.total;
            self.query_sql = st.sql.clone();
            self.query_label = st.label.clone();
        }
    }
}

impl NativeApp {
    fn activate_module(&mut self, module: ModuleKind, window: &mut Window, cx: &mut Context<Self>) {
        if module == ModuleKind::Database && self.fixture_port.is_none() {
            self.error = Some("数据库迁移暂缓；普通终端模式不启动数据库夹具。".into());
            cx.notify();
            return;
        }
        self.flush_db_tab();
        self.module = module;
        match module {
            ModuleKind::Terminal => {
                if let Some(tab) = self
                    .workspace
                    .visible_in(WorkspaceModule::Terminal)
                    .into_iter()
                    .next()
                {
                    let id = tab.id;
                    self.workspace.select(id);
                    self.sync_view_size_to(id);
                    self.push_terminal_snapshot(cx);
                    self.terminal.focus_handle(cx).focus(window, cx);
                } else {
                    self.open_terminal_tab(
                        if self.fixture_port.is_some() {
                            FIXTURE_SSH_ID
                        } else {
                            LOCAL_SHELL_ID
                        },
                        window,
                        cx,
                    );
                }
            }
            ModuleKind::Database => {
                if let Some(tab) = self
                    .workspace
                    .visible_in(WorkspaceModule::Database)
                    .into_iter()
                    .next()
                {
                    let id = tab.id;
                    self.apply_tab_selection(id, window, cx);
                } else {
                    self.open_table_tab(&self.current_table.clone(), window, cx);
                }
            }
        }
        cx.notify();
    }

    fn terminal_connection_title(&self, connection_id: &str) -> String {
        self.connections
            .get(connection_id)
            .map(|record| match record.kind {
                ConnectionKind::Local => record.name.clone(),
                ConnectionKind::Ssh => format!("SSH · {}", record.name),
                ConnectionKind::SshLoopback => format!("测试 SSH · {}", record.name),
                _ => "终端".into(),
            })
            .unwrap_or_else(|| "终端".into())
    }

    fn open_terminal_tab(
        &mut self,
        connection_id: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let n = self.workspace.visible_in(WorkspaceModule::Terminal).len() + 1;
        let base = self.terminal_connection_title(connection_id);
        let title = if n == 1 {
            base.to_string()
        } else {
            format!("{base} {n}")
        };
        let id = self.workspace.open_terminal(connection_id, title);
        let mut session = TerminalSession::new_with_scrollback(
            connection_id,
            self.view_cols,
            self.view_rows,
            self.settings.applied.scrollback_lines as usize,
        );
        if !self
            .sessions
            .values()
            .any(|s| s.connection_id == connection_id)
        {
            session.history_session_id =
                omnipanel_app_core::terminal_history::main_history_session(connection_id);
        }
        self.sessions.insert(id, session);
        self.command_input
            .update(cx, |input, cx| input.set_value("", window, cx));
        self.module = ModuleKind::Terminal;
        self.selected_connection = connection_id.to_string();
        self.push_terminal_snapshot(cx);
        self.terminal.focus_handle(cx).focus(window, cx);
        if connection_id == LOCAL_SHELL_ID {
            self.connect(window, cx);
        }
        cx.notify();
    }

    fn open_table_tab(&mut self, name: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.flush_db_tab();
        let id = self.workspace.open_or_focus_table(FIXTURE_SQLITE_ID, name);
        self.current_table = name.to_string();
        self.query_mode = false;
        self.module = ModuleKind::Database;
        self.selected_connection = FIXTURE_SQLITE_ID.into();
        if self.db_state.contains_key(&id) {
            self.load_db_tab(id);
        } else {
            self.offset = 0;
        }
        self.reload_page(window, cx);
    }

    fn close_tab(&mut self, id: TabId, window: &mut Window, cx: &mut Context<Self>) {
        let module = self.module.into();
        if self.workspace.visible_in(module).len() <= 1 {
            return;
        }
        self.flush_db_tab();
        if self.auth_dialog_tab == Some(id) {
            self.auth_dialog_tab = None;
            self.clear_credentials(window, cx);
        }
        if let Some(removed) = self.workspace.close(id) {
            self.tasks.close_tab(&format!("{id}"));
            if matches!(removed.kind, WorkspaceTabKind::Terminal { .. }) {
                if let Some(sess) = self.sessions.get_mut(&id) {
                    if let Some(token) = sess.ai_cancel.take() {
                        token.cancel();
                    }
                    if let Some(slot) = sess.approval_slot.take() {
                        slot.close_unapproved();
                    }
                    if let Some(req) = sess.ai_request {
                        self.pty_bridge.abort_session(
                            &format!("{id}"),
                            CaptureOutcome::TabClosed {
                                session_id: format!("{id}"),
                                request_id: req,
                            },
                        );
                    }
                }
                self.drop_terminal_session(id);
            }
            self.db_state.remove(&id);
            if self.pending_query.as_ref().map(|(tab, _, _)| *tab) == Some(id) {
                self.pending_query = None;
            }
        }
        if let Some(active) = self.active_id() {
            self.apply_tab_selection(active, window, cx);
        }
        cx.notify();
    }

    fn drop_terminal_session(&mut self, id: TabId) {
        if let Some(mut sess) = self.sessions.remove(&id) {
            if let Some(cancel) = sess.connect_cancel.take() {
                cancel.cancel();
            }
            if self.hostkey_pending.as_ref().is_some_and(|p| p.id == id) {
                self.hostkey_pending = None;
            }
            if let Some(link) = sess.ssh.take() {
                link.close_now();
                let rt = self.runtime.clone();
                let services = self.services.clone();
                let sid = format!("{id}");
                rt.spawn(async move {
                    link.disconnect().await;
                    services.lock().await.disconnect_session(&sid).await;
                });
            }
        }
    }

    fn select_tab(&mut self, id: TabId, window: &mut Window, cx: &mut Context<Self>) {
        self.flush_db_tab();
        self.apply_tab_selection(id, window, cx);
        cx.notify();
    }

    fn apply_tab_selection(&mut self, id: TabId, window: &mut Window, cx: &mut Context<Self>) {
        self.dismiss_completion();
        self.document_drag_task = None;
        for s in self.sessions.values() {
            s.document.selection.borrow_mut().dragging = false;
        }
        if !self.workspace.select(id) {
            return;
        }
        match self.workspace.get(id).map(|t| t.kind.clone()) {
            Some(WorkspaceTabKind::Terminal { connection_id, .. }) => {
                self.module = ModuleKind::Terminal;
                self.selected_connection = connection_id;
                let draft = self
                    .sessions
                    .get(&id)
                    .map(|s| s.command_draft.clone())
                    .unwrap_or_default();
                self.command_input
                    .update(cx, |input, cx| input.set_value(draft, window, cx));
                self.sync_view_size_to(id);
                self.push_terminal_snapshot(cx);
                self.restore_terminal_key_focus(window, cx);
            }
            Some(WorkspaceTabKind::Table { name, .. }) => {
                self.module = ModuleKind::Database;
                self.current_table = name;
                self.query_mode = false;
                self.load_db_tab(id);
                self.reload_page(window, cx);
            }
            Some(WorkspaceTabKind::Query { sql, label, .. }) => {
                self.module = ModuleKind::Database;
                self.query_mode = true;
                self.query_sql = sql;
                self.query_label = label;
                self.load_db_tab(id);
                self.reload_page(window, cx);
            }
            None => {}
        }
    }

    fn reload_page(&mut self, _window: &mut Window, cx: &mut Context<Self>) {
        let Some(id) = self.active_id() else {
            return;
        };
        let query = PageQuery {
            limit: self.limit,
            offset: self.offset,
        };
        let table = self.current_table.clone();
        let sql = if self.query_mode {
            if self.query_sql.trim().is_empty() {
                self.query_input.read(cx).value().to_string()
            } else {
                self.query_sql.clone()
            }
        } else {
            String::new()
        };
        let spec = if self.query_mode {
            QuerySpec::Sql { sql, query }
        } else {
            QuerySpec::Preview { table, query }
        };
        let live = self.tasks.begin(format!("{id}"), TaskKind::DbQuery);
        self.error = None;
        self.query_status = "查询中…（可取消后台执行）".into();
        self.db_state.insert(
            id,
            DbTabState {
                offset: self.offset,
                total: self.total,
                sql: self.query_sql.clone(),
                label: self.query_label.clone(),
            },
        );
        let path = self.fixture_db.clone();
        let cancel = live.cancel.clone();
        let request_id = live.id;
        let rt = self.runtime.clone();
        cx.spawn(async move |this, cx| {
            let result = rt
                .spawn(async move {
                    execute_cancellable(path, spec, cancel, Some(QUERY_DEFAULT_TIMEOUT)).await
                })
                .await;
            let _ = this.update(cx, |this, cx| {
                let mapped = match result {
                    Ok(Ok(page)) => Ok(page),
                    Ok(Err(QueryTaskError::Cancelled)) => Err("查询已取消".into()),
                    Ok(Err(QueryTaskError::TimedOut { elapsed })) => {
                        Err(format!("查询超时（{elapsed:?}）"))
                    }
                    Ok(Err(err)) => Err(format!("查询失败: {err}")),
                    Err(err) => Err(format!("查询任务失败: {err:#}")),
                };
                this.pending_query = Some((id, request_id, mapped));
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    fn flush_pending_query(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some((id, request_id, result)) = self.pending_query.take() else {
            return;
        };
        if !self.tasks.is_current(&format!("{id}"), request_id) {
            return;
        }
        if self.workspace.get(id).is_none() {
            self.tasks.close_tab(&format!("{id}"));
            return;
        }
        match result {
            Ok(page) => {
                self.tasks.complete(&format!("{id}"), request_id);
                if self.active_id() == Some(id) {
                    self.apply_result(page, window, cx);
                    self.query_status = SharedString::default();
                } else {
                    // Per-tab isolation: keep the page on that tab's stored state
                    // without smearing it onto the active tab's table.
                    self.db_state
                        .entry(id)
                        .or_insert(DbTabState {
                            offset: self.offset,
                            total: page.total,
                            sql: String::new(),
                            label: String::new(),
                        })
                        .total = page.total;
                }
            }
            Err(err) => {
                self.tasks.complete(&format!("{id}"), request_id);
                if self.active_id() == Some(id) {
                    self.error = Some(err.clone().into());
                    self.query_status = err.into();
                }
            }
        }
    }

    fn cancel_query(&mut self, cx: &mut Context<Self>) {
        let Some(id) = self.active_id() else {
            return;
        };
        if let Some(req) = self.tasks.current_id(&format!("{id}")) {
            self.tasks.cancel(&format!("{id}"), req);
            self.query_status = "正在取消后台查询…".into();
        }
        cx.notify();
    }

    fn query_in_flight(&self) -> bool {
        let Some(id) = self.active_id() else {
            return false;
        };
        self.tasks.current_id(&format!("{id}")).is_some() && self.module == ModuleKind::Database
    }

    fn apply_result(&mut self, page: QueryResult, window: &mut Window, cx: &mut Context<Self>) {
        self.total = page.total;
        self.table = cx.new(|cx| TableState::new(QueryDelegate::new(page), window, cx));
        self.error = None;
    }

    fn run_query(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.flush_db_tab();
        let sql = self.query_input.read(cx).value().to_string();
        let label = query_source_label(&sql);
        let reuse = matches!(
            self.workspace.active().map(|t| &t.kind),
            Some(WorkspaceTabKind::Query { .. })
        );
        let id = self
            .workspace
            .open_query(FIXTURE_SQLITE_ID, &sql, &label, reuse);
        self.module = ModuleKind::Database;
        self.query_mode = true;
        self.query_sql = sql;
        self.query_label = label;
        self.offset = 0;
        self.workspace.select(id);
        self.reload_page(window, cx);
    }
}

impl NativeApp {
    fn connect(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(id) = self.active_id() else {
            return;
        };
        let Some(session) = self.sessions.get(&id) else {
            return;
        };
        if session.connecting || session.connected() {
            return;
        }
        let Some(record) = self.connections.get(&session.connection_id).cloned() else {
            return;
        };
        match record.kind {
            ConnectionKind::Local => {
                let mut config = omnipanel_app_core::local_pty_core::TerminalConfig::default();
                config.working_dir = std::env::var("HOME").ok().or_else(|| {
                    std::env::current_dir()
                        .ok()
                        .map(|p| p.to_string_lossy().into_owned())
                });
                config.integration_dir = Some(
                    self.data_root
                        .join("shell-integration")
                        .to_string_lossy()
                        .into_owned(),
                );
                // First real-session batch is isolated: no automatic profile
                // hooks/keychain import or writes to ~/.bash_history.
                config
                    .env_vars
                    .push(("OMNIPANEL_NATIVE_SAFE_STARTUP".into(), "1".into()));
                config
                    .env_vars
                    .push(("HISTFILE".into(), "/dev/null".into()));
                self.launch_session(id, SessionSpec::Local(config), window, cx);
            }
            ConnectionKind::Ssh => {
                self.clear_credentials(window, cx);
                self.auth_dialog_tab = Some(id);
                self.secret_input.focus_handle(cx).focus(window, cx);
                cx.notify();
            }
            ConnectionKind::SshLoopback if self.fixture_port.is_some() => {
                let result = self
                    .services
                    .try_lock()
                    .map_err(|_| anyhow::anyhow!("测试服务忙"))
                    .and_then(|services| {
                        may_login_in_process_fixture(&record, self.fixture_port.unwrap())?;
                        services.ssh_config_for_fixture()
                    });
                match result {
                    Ok(config) => {
                        self.launch_session(id, SessionSpec::ExplicitFixture(config), window, cx)
                    }
                    Err(error) => self.error = Some(error.to_string().into()),
                }
            }
            _ => self.error = Some("该连接类型未启用".into()),
        }
    }

    fn clear_credentials(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.secret_input
            .update(cx, |value, cx| value.set_value("", window, cx));
        self.passphrase_input
            .update(cx, |value, cx| value.set_value("", window, cx));
    }

    fn submit_ssh_auth(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(id) = self.auth_dialog_tab else {
            return;
        };
        let Some(session) = self.sessions.get(&id) else {
            return;
        };
        let Some(record) = self.connections.get(&session.connection_id).cloned() else {
            return;
        };
        let result = ssh_config(
            &record,
            self.secret_input.read(cx).value().to_string(),
            self.passphrase_input.read(cx).value().to_string(),
        );
        self.clear_credentials(window, cx);
        let config = match result {
            Ok(value) => value,
            Err(error) => {
                self.error = Some(error.to_string().into());
                cx.notify();
                return;
            }
        };
        self.auth_dialog_tab = None;
        let generation = {
            let session = self.sessions.get_mut(&id).unwrap();
            session.renew_generation();
            session.generation
        };
        let cancel = omnipanel_app_core::CancelToken::new();
        if let Some(session) = self.sessions.get_mut(&id) {
            session.connecting = true;
            session.connect_cancel = Some(cancel.clone());
        }
        let rt = self.runtime.clone();
        let token = cancel.clone();
        let host = config.host.clone();
        let port = config.port;
        self.status = "正在验证SSH主机公钥（认证前）…".into();
        cx.notify();
        cx.spawn(async move |owner, cx| {
            let result = rt.spawn(probe_key(host, port, token)).await;
            let _ = owner.update_in(cx, |this, window, cx| {
                if cancel.is_cancelled()
                    || !this
                        .sessions
                        .get(&id)
                        .is_some_and(|s| s.generation == generation)
                {
                    return;
                }
                match result {
                    Ok(Ok(fingerprint)) => {
                        if let Some(expected) = record.host_key_sha256 {
                            if expected != fingerprint {
                                this.error = Some(
                                    "主机密钥已变化：拒绝认证/连接，未覆盖已信任指纹。".into(),
                                );
                                if let Some(s) = this.sessions.get_mut(&id) {
                                    s.connecting = false;
                                }
                            } else {
                                this.launch_session(
                                    id,
                                    SessionSpec::Ssh {
                                        config,
                                        sha256: fingerprint,
                                    },
                                    window,
                                    cx,
                                );
                            }
                        } else {
                            this.hostkey_pending = Some(HostKeyPending {
                                id,
                                generation,
                                config,
                                fingerprint,
                            });
                            this.status = "等待明确确认SSH主机指纹；尚未认证".into();
                        }
                    }
                    _ => {
                        this.error = Some("SSH握手失败/超时，未认证；可检查目标后重连。".into());
                        if let Some(s) = this.sessions.get_mut(&id) {
                            s.connecting = false;
                        }
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn confirm_host_key(&mut self, trust: bool, window: &mut Window, cx: &mut Context<Self>) {
        let Some(pending) = self.hostkey_pending.take() else {
            return;
        };
        let Some(session) = self.sessions.get(&pending.id) else {
            return;
        };
        if session.generation != pending.generation {
            return;
        }
        let connection_id = session.connection_id.clone();
        if trust {
            match self
                .connections
                .trust_host_key(&connection_id, pending.fingerprint.clone())
            {
                Ok(()) => self.launch_session(
                    pending.id,
                    SessionSpec::Ssh {
                        config: pending.config,
                        sha256: pending.fingerprint,
                    },
                    window,
                    cx,
                ),
                Err(error) => {
                    self.error = Some(error.to_string().into());
                    if let Some(s) = self.sessions.get_mut(&pending.id) {
                        s.connecting = false;
                    }
                }
            }
        } else {
            if let Some(session) = self.sessions.get_mut(&pending.id) {
                session.connecting = false;
                if let Some(cancel) = session.connect_cancel.take() {
                    cancel.cancel();
                }
            }
            self.status = "已拒绝主机公钥，未认证/未开启shell".into();
        }
        self.restore_terminal_key_focus(window, cx);
        cx.notify();
    }

    fn launch_session(
        &mut self,
        id: TabId,
        spec: SessionSpec,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(session) = self.sessions.get_mut(&id) else {
            return;
        };
        if let Some(previous) = session.connect_cancel.take() {
            previous.cancel();
        }
        session.renew_generation();
        let generation = session.generation;
        let cancel = omnipanel_app_core::CancelToken::new();
        session.connect_cancel = Some(cancel.clone());
        session.connecting = true;
        self.error = None;
        self.status = "正在连接终端…".into();
        cx.notify();
        let rt = self.runtime.clone();
        let worker = rt.clone();
        let cols = self.view_cols;
        let rows = self.view_rows;
        let token = cancel.clone();
        cx.spawn(async move |owner, cx| {
            let result = worker.spawn(connect_session(spec, cols, rows, token)).await;
            let _ = owner.update_in(cx, |this, window, cx| {
                let valid = !cancel.is_cancelled()
                    && this
                        .sessions
                        .get(&id)
                        .is_some_and(|s| s.generation == generation);
                if !valid {
                    if let Ok(Ok(link)) = result {
                        rt.spawn(async move {
                            link.disconnect().await;
                        });
                    }
                    return;
                }
                if let Some(session) = this.sessions.get_mut(&id) {
                    session.connecting = false;
                    session.connect_cancel = None;
                }
                match result {
                    Ok(Ok(link)) => {
                        if let Err(error) = this.install_connected_link(id, link) {
                            this.error = Some(format!("终端初始尺寸同步失败：{error:#}").into());
                            this.status = "连接尺寸同步失败，已关闭终端，可重试".into();
                            cx.notify();
                            return;
                        }
                        this.status = "终端已连接".into();
                        this.start_pump(id, cx);
                        if this.active_id() == Some(id) {
                            this.push_terminal_snapshot(cx);
                            this.restore_terminal_key_focus(window, cx);
                        }
                    }
                    Ok(Err(error)) => {
                        this.error = Some(format!("终端连接失败：{error:#}").into());
                        this.status = "连接失败".into();
                    }
                    Err(_) => {
                        this.error = Some("连接任务失败；未回退测试连接，可重试。".into());
                        this.status = "连接失败".into();
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// Runs only after launch_session's generation/cancel check. A layout resize
    /// can occur while connect_session is awaiting transport creation. Reconcile
    /// the real PTY with the latest per-tab dimensions before publishing Ready.
    fn install_connected_link(&mut self, id: TabId, link: SshLink) -> anyhow::Result<()> {
        let Some(session) = self.sessions.get_mut(&id) else {
            link.close_now();
            anyhow::bail!("session closed during connection");
        };
        let (cols, rows) = (session.term_cols, session.term_rows);
        if let Err(error) = link.resize(cols, rows) {
            link.close_now();
            return Err(error.into());
        }
        session.document.freeze(&session.vt.document_snapshot());
        session.ssh = Some(link);
        session.vt = VtTerminal::new_with_history(
            cols as usize,
            rows as usize,
            self.settings.applied.scrollback_lines as usize,
        );
        session.document.reanchor(&session.vt.document_snapshot());
        session.prompt = omnipanel_app_core::ShellPromptTracker::new();
        session.reset_line_buffer();
        session.pump_started = false;
        eprintln!(
            "[terminal-connected-size] tab={id} generation={} cols={cols} rows={rows} transport_resize=ok",
            session.generation
        );
        Ok(())
    }

    fn disconnect(&mut self, cx: &mut Context<Self>) {
        let Some(id) = self.active_id() else {
            return;
        };
        self.cancel_ai(id, cx);
        if let Some(session) = self.sessions.get_mut(&id) {
            session.renew_generation();
            if let Some(cancel) = session.connect_cancel.take() {
                cancel.cancel();
            }
            if let Some(link) = session.ssh.take() {
                link.close_now();
                self.runtime.spawn(async move {
                    link.disconnect().await;
                });
            }
            session.connecting = false;
            session.pump_started = false;
            session.prompt = omnipanel_app_core::ShellPromptTracker::new();
            session.reset_line_buffer();
        }
        if self.hostkey_pending.as_ref().is_some_and(|p| p.id == id) {
            self.hostkey_pending = None;
        }
        self.status = "已断开；历史保留，可重新连接".into();
        self.push_terminal_snapshot(cx);
        cx.notify();
    }

    fn start_pump(&mut self, id: TabId, cx: &mut Context<Self>) {
        let Some(sess) = self.sessions.get_mut(&id) else {
            return;
        };
        if sess.pump_started {
            return;
        }
        let Some(link) = sess.ssh.clone() else {
            return;
        };
        sess.pump_started = true;
        let generation = sess.generation;
        let connection_id = sess.connection_id.clone();
        let addr = self
            .connections
            .get(&connection_id)
            .map(|r| r.name.clone())
            .unwrap_or_else(|| "终端".into());
        // P1：PTY 读取已下沉到 app-core 的 `OutputPump`（Tokio 后台按批读取）；
        // 后台投递批次后经 `UiBridge::mark()` 唤醒，GPUI 主线程按帧合并消费，
        // 每帧最多重绘一次。
        let bridge = self.bridge.clone();
        let read_bridge = bridge.clone();
        let mut pump = omnipanel_app_core::OutputPump::spawn_on(&self.runtime, link, move || {
            read_bridge.mark();
        });
        cx.spawn(async move |this, cx| {
            loop {
                bridge.notified().await;
                if !bridge.begin_frame() {
                    continue;
                }
                let drained = pump.try_drain();
                let evs = drained.events;
                let disconnected = drained.closed;
                let closed = this
                    .update(cx, |this, cx| {
                        if !this.sessions.get(&id).is_some_and(|s| s.generation == generation) { return true; }
                        let closed = {
                            let Some(sess) = this.sessions.get_mut(&id) else {
                                return true;
                            };
                            let mut got_data = false;
                            let mut chunk = Vec::new();
                            for ev in evs {
                                match ev {
                                    SshLinkEvent::Data(bytes) => {
                                        got_data = true;
                                        sess.vt.advance(&bytes);
                                        chunk.extend_from_slice(&bytes);
                                    }
                                    SshLinkEvent::Error(err) => this.error = Some(err.into()),
                                    SshLinkEvent::Disconnected | SshLinkEvent::Exit(_) => {
                                        this.status = "终端已断开".into();
                                    }
                                    SshLinkEvent::Dropped { count } => sess.dropped = count,
                                }
                            }
                            let snap = sess.vt.snapshot();
                            sess.alt_screen = snap.alt_screen;
                            if got_data {
                                let marks = sess.prompt.on_pty_bytes(
                                    &chunk,
                                    &snap.plain_text(),
                                    snap.alt_screen,
                                );
                                this.pty_bridge
                                    .on_pty_bytes(&format!("{id}"), &chunk, &marks);
                                for mark in &marks {
                                    if let omnipanel_app_core::Osc133::CommandEnd{exit:Some(code)}=mark {
                                        if let Some(row)=sess.submitted_history_id.take() {
                                            if this.settings.applied.history_persist {
                                                if let Some(store)=this.history.store.as_ref() {
                                                    if let Err(err)=store.complete_submitted(&sess.history_session_id,&row,*code) {
                                                        this.history.error=Some(format!("终端完成状态保存失败：{err}"));
                                                    }
                                                }
                                            }
                                        }
                                    }
                                }
                                if sess.prompt.state == ShellRunState::Idle
                                    && !snap.alt_screen
                                    && sess.typed_line.trim().is_empty()
                                {
                                    if sess.prompt.visible_input(&snap.plain_text())
                                        .is_some_and(|t| t.trim().is_empty())
                                    {
                                        sess.document
                                            .capture_cleared_prompt(&sess.vt.document_snapshot());
                                    }
                                    if let Some(visible) =
                                        sess.prompt.visible_input(&snap.plain_text())
                                    {
                                        sess.typed_line = visible.to_string();
                                    }
                                }
                                if sess.prompt.state == ShellRunState::Idle
                                    && sess.agent_phase == ShellAgentPhase::Executing
                                {
                                    sess.agent_phase = ShellAgentPhase::Idle;
                                    sess.work_status = WorkStatus::Done;
                                    let code = sess.prompt.last_exit_code;
                                    let result = sess.ai_request.and_then(|req| this.pty_bridge.completed(&format!("{id}"), req));
                                    if let Some(turn) = sess.current_turn_mut() {
                                        turn.on_execution_finished(code);
                                        if let Some(CaptureOutcome::Finished { exit_code, output, truncated, .. }) = result {
                                            turn.result = Some(omnipanel_app_core::inline_ai::ExecutionResult { exit_code, output, truncated });
                                        }
                                    }
                                }
                            }
                            if let Some(link) = &sess.ssh {
                                sess.dropped = link.dropped_count();
                                if sess.dropped > 0 {
                                    this.status = format!(
                                        "已连接 {addr} · 输出背压，丢弃 {} 块",
                                        sess.dropped
                                    )
                                    .into();
                                }
                            }
                            sess.ssh.as_ref().map(|s| s.is_closed()).unwrap_or(true)
                        };
                        if this.workspace.active_id() == Some(id) {
                            this.push_terminal_snapshot(cx);
                        }
                        cx.notify();
                        closed
                    })
                    .unwrap_or(true);
                if closed || disconnected {
                    break;
                }
            }
            let _ = this.update(cx, |this, cx| {
                if !this.sessions.get(&id).is_some_and(|s| s.generation == generation) { return; }
                if this.sessions.get(&id).is_some_and(|s| s.pending.is_some() || s.work_status.can_stop()) { this.cancel_ai(id, cx); }
                if let Some(session) = this.sessions.get_mut(&id) {
                    session.connecting=false; session.pump_started=false;
                    session.prompt = omnipanel_app_core::ShellPromptTracker::new();
                    if let Some(link) = session.ssh.take() {
                        link.close_now(); this.runtime.spawn(async move { link.disconnect().await; });
                    }
                }
                this.status = format!("{addr} 已断开（历史保留）").into();
                if this.active_id() == Some(id) { this.push_terminal_snapshot(cx); }
                cx.notify();
            });
        })
        .detach();
    }

    pub(super) fn toggle_input_mode(&mut self, cx: &mut Context<Self>) {
        let Some(id) = self.active_id() else {
            return;
        };
        if let Some(sess) = self.sessions.get_mut(&id) {
            sess.input_mode = sess.input_mode.toggle();
            let mode = sess.input_mode;
            self.workspace.set_input_mode(id, mode);
            self.status = format!("已切换到{}（内部 ID {}）", mode.zh_label(), mode.as_id()).into();
        }
        cx.notify();
    }

    fn audit_input(&self, stage: &str, text: &str, request: Option<RequestId>) {
        if self.fixture_port.is_none() {
            return;
        }
        crate::input_audit::trace(
            stage,
            &self
                .active_id()
                .map(|id| format!("{id}"))
                .unwrap_or_default(),
            self.term()
                .map(|s| format!("{:?}", s.input_mode))
                .unwrap_or_default()
                .as_str(),
            text,
            request,
        );
    }

    fn command_bar_ready(&self) -> bool {
        self.term().is_some_and(|s| {
            s.connected()
                && !s.alt_screen
                && !s.prompt.blocks_nl_ai()
                && s.pending.is_none()
                && !s.work_status.can_stop()
                && !matches!(
                    s.agent_phase,
                    ShellAgentPhase::Streaming
                        | ShellAgentPhase::Executing
                        | ShellAgentPhase::AwaitingApproval
                        | ShellAgentPhase::Observing
                )
        })
    }

    pub(super) fn submit_command_bar(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        use omnipanel_app_core::commandbar::{
            CommandBarIntent, commandbar_intent, write_commandbar_shell,
        };
        let Some(id) = self.active_id() else {
            return;
        };
        if self.provider_settings.open
            || self.settings.open
            || self.add_dialog_open
            || self.auth_dialog_tab.is_some()
            || self.hostkey_pending.is_some()
            || self.history.open
            || self.completion.open
            || self.search.query_focused(window, cx)
            || self.term().map(|s| s.input_mode) != Some(TerminalInputMode::External)
        {
            return;
        }
        let text = self.command_input.read(cx).value().to_string();
        let intent = commandbar_intent(&text);
        if matches!(intent, CommandBarIntent::Empty) {
            return;
        }
        if !self.command_bar_ready() {
            self.error=Some("命令栏未提交：终端未连接、忙碌/TUI/未知提示符，或有AI/待审批任务；草稿保留。前台按键/Ctrl+C走直通。".into());
            cx.notify();
            return;
        }
        self.audit_input("command-submit", &text, None);
        let accepted = match intent {
            CommandBarIntent::Ai(query) => self.start_ai(id, query, cx).is_some(),
            CommandBarIntent::Plan(_) => {
                self.error=Some("旧版 !!plan 工作流面板尚未迁移；未执行Shell、未发送模型。请用 # 或 /agent 明确发起AI请求。".into());
                false
            }
            CommandBarIntent::Shell(command) => {
                let s = self.sessions.get_mut(&id).unwrap();
                let plain = s.vt.snapshot().plain_text();
                let existing =
                    omnipanel_app_core::input_line_at_pty(&s.prompt, &plain, &s.typed_line);
                if !existing.trim().is_empty() || !s.utf8_buf.is_empty() {
                    self.error = Some(
                        "PTY尚有直通草稿；未拼接或覆盖。请切直通检查/清空该草稿后再提交命令栏。"
                            .into(),
                    );
                    false
                } else {
                    let link = s.ssh.as_ref().unwrap();
                    match write_commandbar_shell(link, &mut s.prompt, &command) {
                        Ok(()) => {
                            s.reset_line_buffer();
                            self.record_history(id, &command);
                            self.error = None;
                            self.status = "命令已提交到当前真实PTY，等待实际输出/退出状态".into();
                            true
                        }
                        Err(error) => {
                            self.error = Some(format!("命令未提交：{error:#}；草稿保留").into());
                            false
                        }
                    }
                }
            }
            CommandBarIntent::Empty => false,
        };
        if accepted {
            self.command_input
                .update(cx, |input, cx| input.set_value("", window, cx));
            if let Some(s) = self.sessions.get_mut(&id) {
                s.command_draft.clear();
                s.history_browse.reset();
            }
            self.push_terminal_snapshot(cx);
            self.restore_terminal_key_focus(window, cx);
        }
        cx.notify();
    }
}

impl NativeApp {
    /// Shared by 直通 (interactive NL Enter → RouteAi) and 命令栏 submit.
    /// Both modes run the same official execute / tool_result / confirm loop.
    fn start_ai(&mut self, id: TabId, prompt: String, cx: &mut Context<Self>) -> Option<RequestId> {
        if !self.sessions.contains_key(&id) {
            return None;
        }
        if let Some(sess) = self.sessions.get(&id) {
            if sess.alt_screen || sess.prompt.blocks_nl_ai() {
                self.error = Some(
                    "当前终端尚未处于可信空闲提示符；未发送 AI 请求，按键仍交给前台程序。".into(),
                );
                cx.notify();
                return None;
            }
            if sess.pending.is_some()
                || matches!(
                    sess.agent_phase,
                    ShellAgentPhase::Streaming | ShellAgentPhase::Executing
                )
            {
                return None;
            }
        }
        // Deliberately only log the public fixture literal; never arbitrary shell
        // input, credentials or model prompts.
        if self.fixture_port.is_some() && prompt.contains("夹具命令") {
            let exact = prompt == "请连续执行两条夹具命令";
            eprintln!(
                "[fixture-input] tab={id} chars={} exact_standalone={exact} text={}",
                prompt.chars().count(),
                if exact {
                    "请连续执行两条夹具命令"
                } else {
                    "<not-logged>"
                }
            );
        }
        let live = self.tasks.begin(format!("{id}"), TaskKind::AiStream);
        self.audit_input("ai-request-accepted", &prompt, Some(live.id));
        if let Some(sess) = self.sessions.get_mut(&id) {
            sess.last_prompt = prompt.clone();
            sess.agent_phase = ShellAgentPhase::Streaming;
            sess.work_status = WorkStatus::Thinking;
            sess.ai_stream.clear();
            sess.ai_thinking.clear();
            sess.pending = None;
            sess.ai_notice = None;
            sess.ai_request = Some(live.id);
            sess.ai_cancel = Some(live.cancel.clone());
            sess.approval_slot = None;
            let turn = sess.ai_timeline.len();
            if sess.input_mode == TerminalInputMode::External {
                sess.document.begin_ai(&sess.vt.document_snapshot(), turn);
            } else {
                sess.document
                    .begin_ai_after_line_clear(&sess.vt.document_snapshot(), turn);
            }
            let event = AiTimelineTurn::start(&prompt);
            sess.ai_timeline.push(event);
            sess.document_scroll.scroll_to_bottom();
        }
        let title = session_tab_title(
            &self.terminal_connection_title(&self.sessions[&id].connection_id),
            &prompt,
        );
        self.workspace.set_terminal_title(id, title);
        self.error = None;
        self.push_terminal_snapshot(cx);
        cx.notify();
        let use_mock = self.ai_use_mock;
        let configured = if !use_mock {
            self.provider_settings
                .applied
                .backend(self.provider_settings.credential.as_deref().unwrap_or(""))
        } else {
            Err("explicit mock".into())
        };
        if !use_mock && configured.is_err() {
            self.apply_ai_result(id, live.id, Ok(Err(AiError::Unconfigured {
                message: "AI 未配置：此请求未发送给模型，未执行任何命令。请在更多操作→AI Provider配置中明确填写provider/endpoint/model与仅内存key；本版本不会静默使用模拟 AI。".into(),
            })), cx);
            return Some(live.id);
        }
        let provider_config = self.provider_settings.applied.clone();
        let pty_bridge = self.pty_bridge.clone();
        let rt = self.runtime.clone();
        let session_id = format!("{id}");
        let target_label = self
            .connections
            .get(&self.sessions[&id].connection_id)
            .map(|r| {
                format!(
                    "{} · {} · 会话 {id}",
                    if r.kind == ConnectionKind::Local {
                        "本地PTY"
                    } else {
                        "SSH"
                    },
                    r.name
                )
            })
            .unwrap_or_else(|| format!("终端 {id}"));
        let cancel = live.cancel.clone();
        let request_id = live.id;
        let generation = self.sessions[&id].generation;
        let deliver_cancel = cancel.clone();
        cx.spawn(async move |this, cx| {
            if use_mock || configured.is_ok() {
                // Official InternalOrchestrator + labeled IR fixture. 思考 /
                // 流式 still arrive incrementally. Not a real model.
                let mut official = if let Ok(provider) = configured {
                    let label = if provider_config.endpoint.starts_with("http://127.0.0.1:") {
                        "本地OpenAI-compatible HTTP/SSE协议服务；不代表真实模型智力"
                    } else {
                        "明确配置的OpenAI-compatible provider；逐tool批准"
                    };
                    omnipanel_app_core::ai::official_loop::spawn_configured_turn(
                        &rt,
                        provider,
                        provider_config.model,
                        label.into(),
                        prompt,
                        session_id,
                        target_label,
                        request_id,
                        cancel,
                        pty_bridge,
                    )
                } else {
                    spawn_gui_official_turn(
                        &rt,
                        prompt,
                        session_id,
                        target_label,
                        request_id,
                        cancel,
                        pty_bridge,
                    )
                };
                let _ = this.update(cx, |this, _cx| {
                    if let Some(sess) = this.sessions.get_mut(&id) {
                        if sess.generation != generation || sess.ai_request != Some(request_id) {
                            deliver_cancel.cancel();
                            official.slot.close_unapproved();
                            return;
                        }
                        sess.approval_slot = Some(official.slot.clone());
                    }
                });
                loop {
                    // Poll on the GPUI thread as for PTY output. Never let a
                    // Tokio worker own/wake a GPUI foreground task's waker.
                    let item = match official.rx.try_recv() {
                        Ok(item) => item,
                        Err(tokio::sync::mpsc::error::TryRecvError::Empty) => {
                            cx.background_executor()
                                .timer(std::time::Duration::from_millis(16))
                                .await;
                            continue;
                        }
                        Err(tokio::sync::mpsc::error::TryRecvError::Disconnected) => break,
                    };
                    let stop = this.update(cx, |this, cx| {
                        if this
                            .sessions
                            .get(&id)
                            .is_none_or(|s| s.generation != generation)
                        {
                            deliver_cancel.cancel();
                            return true;
                        }
                        this.apply_ai_event_item(id, request_id, item, cx)
                    });
                    match stop {
                        Ok(true) | Err(_) => break,
                        Ok(false) => {}
                    }
                }
            } else {
                let result = rt
                    .spawn(async move {
                        let req = StreamSession::new(session_id, prompt).with_target(target_label);
                        UnconfiguredProvider.stream(req, cancel).await
                    })
                    .await;
                let _ = this.update(cx, |this, cx| {
                    this.apply_ai_result(id, request_id, result, cx);
                });
            }
        })
        .detach();
        Some(request_id)
    }

    fn cancel_ai(&mut self, id: TabId, cx: &mut Context<Self>) {
        if let Some(req) = self.sessions.get(&id).and_then(|s| s.ai_request) {
            self.tasks.cancel(&format!("{id}"), req);
        }
        if let Some(sess) = self.sessions.get_mut(&id) {
            if let Some(token) = &sess.ai_cancel {
                token.cancel();
            }
            if let Some(slot) = sess.approval_slot.take() {
                slot.close_unapproved();
            }
            if let Some(req) = sess.ai_request {
                self.pty_bridge.abort(
                    &format!("{id}"),
                    Some(req),
                    CaptureOutcome::Cancelled {
                        session_id: format!("{id}"),
                        request_id: req,
                    },
                );
            }
            sess.pending = None;
            sess.agent_phase = ShellAgentPhase::Cancelled;
            sess.work_status = WorkStatus::Cancelled;
            if let Some(turn) = sess.current_turn_mut() {
                turn.on_cancelled();
                turn.notice = Some("AI 已停止。已批准的终端命令不会自动终止。".into());
            }
            sess.ai_notice = Some("AI 已停止。已批准的终端命令不会自动终止。".into());
        }
        self.status = "已停止 AI 请求".into();
        cx.notify();
    }

    fn retry_ai(&mut self, id: TabId, cx: &mut Context<Self>) {
        let prompt = self
            .sessions
            .get(&id)
            .map(|s| s.last_prompt.clone())
            .unwrap_or_default();
        if prompt.trim().is_empty() {
            return;
        }
        if let Some(sess) = self.sessions.get_mut(&id) {
            sess.agent_phase = ShellAgentPhase::Idle;
            sess.work_status = WorkStatus::Input;
        }
        self.start_ai(id, prompt, cx);
    }

    fn apply_ai_event_item(
        &mut self,
        id: TabId,
        request_id: RequestId,
        item: Result<AiEvent, AiError>,
        cx: &mut Context<Self>,
    ) -> bool {
        if self.sessions.get(&id).is_none() {
            return true;
        }
        if !self.tasks.is_current(&format!("{id}"), request_id) {
            return true;
        }
        if self.sessions.get(&id).and_then(|s| s.ai_request) != Some(request_id) {
            return true;
        }
        if self
            .sessions
            .get(&id)
            .map(|s| s.work_status == WorkStatus::Cancelled)
            .unwrap_or(false)
        {
            // User already stopped; drop late mock chunks / proposal.
            return true;
        }
        match item {
            Err(err) => {
                self.apply_ai_result(id, request_id, Ok(Err(err)), cx);
                true
            }
            Ok(ev) => {
                let terminal = matches!(
                    ev,
                    AiEvent::Done { .. } | AiEvent::Failed { .. } | AiEvent::Cancelled { .. }
                );
                self.apply_one_ai_event(id, ev);
                if self.active_id() == Some(id) {
                    self.push_terminal_snapshot(cx);
                }
                cx.notify();
                terminal
            }
        }
    }

    fn apply_one_ai_event(&mut self, id: TabId, ev: AiEvent) {
        let Some(sess) = self.sessions.get_mut(&id) else {
            return;
        };
        if sess.work_status == WorkStatus::Cancelled && !matches!(ev, AiEvent::Cancelled { .. }) {
            return;
        }
        match ev {
            AiEvent::Notice { text } => {
                sess.ai_notice = Some(text.clone());
                if let Some(turn) = sess.current_turn_mut() {
                    turn.notice = Some(text);
                }
            }
            AiEvent::Thinking { text } => {
                if !sess.ai_thinking.is_empty() {
                    sess.ai_thinking.push(' ');
                }
                sess.ai_thinking.push_str(&text);
                if sess.pending.is_none() {
                    sess.work_status = WorkStatus::Thinking;
                }
                if let Some(turn) = sess.current_turn_mut() {
                    turn.on_thinking(&text);
                }
            }
            AiEvent::TextDelta { text } => {
                let idx = sess.ai_timeline.len().saturating_sub(1);
                if sess
                    .ai_timeline
                    .last()
                    .is_some_and(|t| t.confirm == ConfirmState::Approved)
                {
                    sess.document.followup(&sess.vt.document_snapshot(), idx);
                }
                sess.ai_stream.push_str(&text);
                if sess.pending.is_none() {
                    sess.work_status = WorkStatus::Streaming;
                    sess.agent_phase = ShellAgentPhase::Streaming;
                }
                if let Some(turn) = sess.current_turn_mut() {
                    turn.on_followup_delta(&text);
                }
                sess.document_scroll.scroll_to_bottom();
            }
            AiEvent::CommandProposed(cmd) => {
                // Each tool step is a separate approval node. Previously the
                // second proposal overwrote the first command in the same turn.
                if sess.ai_timeline.last().is_some_and(|t| t.command.is_some()) {
                    let idx = sess.ai_timeline.len();
                    sess.document.begin_ai(&sess.vt.document_snapshot(), idx);
                    sess.ai_timeline.push(AiTimelineTurn::start(""));
                }
                if let Some(turn) = sess.current_turn_mut() {
                    turn.on_proposed(cmd.command.clone());
                }
                if std::env::var_os("OMNIPANEL_NATIVE_FIXTURE_INPUT_TRACE").is_some() {
                    let kind = match cmd.command.as_str() {
                        "echo MOCK-ROUND8-FIRST" => "FIRST",
                        "echo MOCK-ROUND8-SECOND" => "SECOND",
                        _ => "OTHER",
                    };
                    eprintln!(
                        "[fixture-proposal-ui] tab={id} request={:?} mode={:?} turn={} kind={kind}",
                        sess.ai_request,
                        sess.input_mode,
                        sess.ai_timeline.len()
                    );
                }
                sess.pending = Some(cmd);
                sess.agent_phase = ShellAgentPhase::AwaitingApproval;
                sess.work_status = WorkStatus::AwaitingConfirm;
                sess.document_scroll.scroll_to_bottom();
            }
            AiEvent::Done { .. } => {
                if sess.pending.is_none() && sess.work_status != WorkStatus::Failed {
                    sess.agent_phase = ShellAgentPhase::Idle;
                    sess.work_status = WorkStatus::Done;
                }
            }
            AiEvent::Failed { message, .. } => {
                sess.ai_notice = Some(message.clone());
                if let Some(turn) = sess.current_turn_mut() {
                    turn.notice = Some(message);
                    turn.target_hint = "请求失败 · 未自动执行".into();
                }
                sess.agent_phase = ShellAgentPhase::Idle;
                sess.work_status = WorkStatus::Failed;
                sess.pending = None;
            }
            AiEvent::Cancelled { .. } => {
                sess.agent_phase = ShellAgentPhase::Cancelled;
                sess.work_status = WorkStatus::Cancelled;
                sess.pending = None;
            }
        }
    }

    fn apply_ai_result(
        &mut self,
        id: TabId,
        request_id: RequestId,
        result: Result<Result<Vec<AiEvent>, AiError>, tokio::task::JoinError>,
        cx: &mut Context<Self>,
    ) {
        if self.sessions.get(&id).is_none() {
            return;
        }
        if !self.tasks.is_current(&format!("{id}"), request_id) {
            // Closed tab, superseded retry, or already stopped: drop late events.
            return;
        }
        if self.sessions.get(&id).and_then(|s| s.ai_request) != Some(request_id) {
            return;
        }
        let evs = match result {
            Ok(Ok(evs)) => evs,
            Ok(Err(AiError::Unconfigured { message })) => {
                if let Some(sess) = self.sessions.get_mut(&id) {
                    sess.agent_phase = ShellAgentPhase::Idle;
                    sess.work_status = WorkStatus::Input;
                    sess.ai_notice = Some(message.clone());
                    sess.ai_cancel = None;
                    sess.ai_request = None;
                    if let Some(turn) = sess.ai_timeline.last_mut() {
                        turn.notice = Some(message.clone());
                        turn.target_hint = "未发送 · 未执行".into();
                    }
                }
                self.status = "AI 未配置".into();
                self.tasks.complete(&format!("{id}"), request_id);
                cx.notify();
                return;
            }
            Ok(Err(AiError::Cancelled)) => {
                if let Some(sess) = self.sessions.get_mut(&id) {
                    sess.agent_phase = ShellAgentPhase::Cancelled;
                    sess.work_status = WorkStatus::Cancelled;
                    sess.ai_notice = Some("已取消".into());
                }
                self.tasks.complete(&format!("{id}"), request_id);
                cx.notify();
                return;
            }
            Ok(Err(err)) => {
                if let Some(sess) = self.sessions.get_mut(&id) {
                    sess.agent_phase = ShellAgentPhase::Idle;
                    sess.work_status = WorkStatus::Failed;
                    sess.ai_notice = Some(err.to_string());
                }
                self.error = Some(format!("AI 失败: {err}").into());
                self.tasks.complete(&format!("{id}"), request_id);
                cx.notify();
                return;
            }
            Err(err) => {
                self.error = Some(format!("AI 任务失败: {err:#}").into());
                if let Some(sess) = self.sessions.get_mut(&id) {
                    sess.agent_phase = ShellAgentPhase::Idle;
                    sess.work_status = WorkStatus::Failed;
                }
                self.tasks.complete(&format!("{id}"), request_id);
                cx.notify();
                return;
            }
        };
        for ev in evs {
            self.apply_one_ai_event(id, ev);
        }
        cx.notify();
    }

    fn apply_approval(&mut self, id: TabId, decision: ApprovalDecision, cx: &mut Context<Self>) {
        let Some(pending) = self.sessions.get(&id).and_then(|s| s.pending.clone()) else {
            return;
        };
        if self
            .provider_settings
            .credential
            .as_ref()
            .is_some_and(|key| pending.command.contains(key))
        {
            self.cancel_ai(id, cx);
            self.error = Some("提案包含内存凭据：拒绝写入PTY/history；请求已取消".into());
            cx.notify();
            return;
        }
        let expected = format!("{id}");
        let mut history_command = None;
        match resolve_approved_write(&pending, decision, &expected) {
            ApprovalOutcome::Write { bytes, session_id } => {
                if expected != session_id {
                    self.error = Some("提案与当前会话不一致，未写入 PTY。".into());
                    cx.notify();
                    return;
                }
                let Some(sess) = self.sessions.get_mut(&id) else {
                    return;
                };
                if let Some(link) = &sess.ssh {
                    if let Some(req) = sess.ai_request {
                        self.pty_bridge.ensure_started(
                            expected.clone(),
                            req,
                            pending.command.clone(),
                        );
                    }
                    if let Err(err) = link.write(&bytes) {
                        self.error = Some(format!("执行失败: {err:#}").into());
                        if let Some(slot) = sess.approval_slot.as_ref() {
                            slot.submit(ApprovalDecision::Reject);
                        }
                    } else {
                        sess.agent_phase = ShellAgentPhase::Executing;
                        sess.work_status = WorkStatus::Executing;
                        history_command = Some(pending.command.clone());
                        sess.prompt.on_user_submit(&pending.command);
                        sess.pending = None;
                        if let Some(turn) = sess.current_turn_mut() {
                            turn.on_approved();
                        }
                        if let Some(slot) = sess.approval_slot.as_ref() {
                            slot.submit(decision);
                        }
                        self.status =
                            format!("已按「同意并执行」写入当前会话 {}。", pending.session_id)
                                .into();
                    }
                } else {
                    self.error = Some("尚未连接，无法执行已确认的命令。".into());
                }
            }
            ApprovalOutcome::NeedSecondConfirm => {
                self.status = "该命令需要二次「确认执行」。不会自动执行。".into();
            }
            ApprovalOutcome::Cancelled => {
                if let Some(sess) = self.sessions.get_mut(&id) {
                    if let Some(slot) = sess.approval_slot.as_ref() {
                        slot.submit(ApprovalDecision::Cancel);
                    }
                    sess.pending = None;
                    sess.agent_phase = ShellAgentPhase::Cancelled;
                    sess.work_status = WorkStatus::Cancelled;
                    if let Some(turn) = sess.current_turn_mut() {
                        turn.on_cancelled();
                    }
                }
                self.status = "已取消 AI 命令，未写入 PTY。".into();
            }
            ApprovalOutcome::Refused { message } => {
                if let Some(sess) = self.sessions.get_mut(&id) {
                    if let Some(slot) = sess.approval_slot.as_ref() {
                        slot.submit(ApprovalDecision::Reject);
                    }
                }
                self.error = Some(message.into());
            }
        }
        self.push_terminal_snapshot(cx);
        if let Some(command) = history_command {
            self.record_history(id, &command);
        }
        cx.notify();
    }

    fn add_ssh_connection(&mut self, cx: &mut Context<Self>) {
        let name = self.add_name_input.read(cx).value().to_string();
        let host = self.add_host_input.read(cx).value().to_string();
        let user = self.add_user_input.read(cx).value().to_string();
        let port = match self.add_port_input.read(cx).value().parse::<u16>() {
            Ok(p) if p > 0 => p,
            _ => {
                self.error = Some("SSH端口应为1–65535".into());
                cx.notify();
                return;
            }
        };
        let id = format!(
            "ssh-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_nanos()
        );
        match self
            .connections
            .add_ssh(id, name, host, port, user, self.add_auth_key)
        {
            Ok(record) => {
                self.selected_connection = record.id;
                self.add_dialog_open = false;
                self.status =
                    "SSH配置已保存（仅非秘密元数据），尚未连接。请在侧栏打开并连接。".into();
                self.error = None;
            }
            Err(_) => self.error = Some("SSH配置无效；请检查名称/主机/端口/用户名。".into()),
        }
        cx.notify();
    }

    fn live_workspace(&self, ssh_label: &str) -> LiveWorkspace {
        match self.workspace.active().map(|t| &t.kind) {
            Some(WorkspaceTabKind::Terminal { .. }) | None => {
                let (alt, cols, rows, scroll, gate) = self
                    .term()
                    .map(|s| {
                        (
                            s.alt_screen,
                            s.term_cols,
                            s.term_rows,
                            s.vt.display_offset(),
                            s.prompt.status_suffix(),
                        )
                    })
                    .unwrap_or((
                        false,
                        self.view_cols,
                        self.view_rows,
                        0,
                        " · 提示符未知".into(),
                    ));
                LiveWorkspace::Terminal {
                    ssh_label: ssh_label.to_string(),
                    alt_screen: alt,
                    cols,
                    rows,
                    scroll_back: scroll,
                    pty_gate: gate,
                }
            }
            Some(WorkspaceTabKind::Table { name, .. }) => LiveWorkspace::TableBrowse {
                table: name.clone(),
                page: self.page_label(),
            },
            Some(WorkspaceTabKind::Query { label, .. }) => LiveWorkspace::ReadonlyQuery {
                label: if label.is_empty() {
                    "查询结果".into()
                } else {
                    label.clone()
                },
                page: self.page_label(),
            },
        }
    }

    fn page_label(&self) -> String {
        let start = self.offset.saturating_add(1);
        match self.total {
            Some(total) if total == 0 => "0 行".into(),
            Some(total) => {
                let end = (self.offset as u64 + self.limit as u64).min(total);
                format!("{start}–{end} / {total}")
            }
            None => format!("本页最多 {} 行（总数未知）", self.limit),
        }
    }

    fn open_or_focus_connection(&mut self, id: &str, window: &mut Window, cx: &mut Context<Self>) {
        if id == FIXTURE_SQLITE_ID {
            self.activate_module(ModuleKind::Database, window, cx);
            return;
        }
        if let Some(existing) = self.workspace.tabs().iter().find(|t| {
            matches!(
                &t.kind,
                WorkspaceTabKind::Terminal { connection_id, .. } if connection_id == id
            )
        }) {
            let tab_id = existing.id;
            self.select_tab(tab_id, window, cx);
            return;
        }
        self.open_terminal_tab(id, window, cx);
    }
}

impl Render for NativeApp {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.sync_window_material(cx);
        self.flush_pending_query(window, cx);
        self.ensure_subscribed(window, cx);
        self.reconcile_completion(window, cx);
        if self.search.open
            && self.term().is_some_and(|s| {
                omnipanel_app_core::tui_takes_full_pane(s.alt_screen, s.prompt.blocks_nl_ai())
            })
        {
            self.close_search(window, cx);
        }
        if self.search.open && self.search.pending_scroll {
            self.scroll_search_match();
        }
        let error_line = self.error.clone().unwrap_or_else(|| "".into());
        let showing_terminal = self.showing_terminal();
        let ssh_label = self.term().map(|s| s.ssh_label()).unwrap_or("未连接");
        let connected = self.term().map(|s| s.connected()).unwrap_or(false);

        let sidebar = self.render_sidebar(cx);
        let rail = self.render_rail(cx, ssh_label);
        let workspace = self.render_workspace(cx, showing_terminal, connected, error_line.clone());
        let titlebar = self.render_titlebar(window, cx);
        let owner = cx.entity().downgrade();
        let status = div().absolute().left(px(theme::SIDEBAR_W)).right_0().bottom_0()
            .h(px(theme::STATUSBAR_H)).overflow_hidden()
            .child(status_bar(self.terminal_footer(ssh_label,cx), "UTF-8 · locale未知 · 逐命令确认", error_line))
            .child(canvas(move |bounds, window, app| {
                let client = window.viewport_size();
                let _ = owner.update(app, |this, _| {
                    if this.last_status_bounds != Some(bounds) {
                        eprintln!("[shell-layout] client={client:?} status={bounds:?} status_in_client={} window={:?}",
                            bounds.bottom() <= client.height && bounds.top() >= px(0.), window.window_bounds());
                        this.last_status_bounds = Some(bounds);
                    }
                });
            }, |_,_,_,_| {}).absolute().inset_0().size_full());
        // Chrome is pinned to the real client, not to the natural height of a
        // flex item containing a scroller. No document child sizes this root.
        let mut root = div()
            .track_focus(&self.shell_focus)
            .relative()
            // Root's client-side frame owns shadow/border insets. Percent size
            // here is the bounded inner surface, NOT the larger OS viewport.
            .size_full()
            .overflow_hidden()
            .bg(theme::window_backdrop())
            .text_color(theme::fg())
            .text_size(px(theme::FONT_SIZE))
            .child(
                div()
                    .absolute()
                    .left_0()
                    .top(px(crate::titlebar::HEIGHT))
                    .bottom_0()
                    .w(px(theme::SIDEBAR_W))
                    .child(sidebar),
            )
            .child(
                div()
                    .absolute()
                    .left(px(theme::SIDEBAR_W))
                    .right_0()
                    .top(px(crate::titlebar::HEIGHT))
                    .bottom(px(theme::STATUSBAR_H))
                    .flex()
                    .flex_col()
                    .min_h_0()
                    .overflow_hidden()
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .flex_1()
                            .min_h_0()
                            .overflow_hidden()
                            .child(rail)
                            .child(workspace),
                    ),
            )
            .child(status)
            .child(
                div()
                    .absolute()
                    .top_0()
                    .left_0()
                    .right_0()
                    .h(px(crate::titlebar::HEIGHT))
                    .child(titlebar),
            );
        if self.history.open {
            root = root.child(self.render_history(cx));
        }
        if self.add_dialog_open {
            root = root.child(self.render_add_connection_dialog(cx));
        }
        if self.auth_dialog_tab.is_some() || self.hostkey_pending.is_some() {
            root = root.child(self.render_auth_dialog(cx));
        }
        if self.settings.open {
            root = root.child(self.render_terminal_settings(cx));
        }
        if self.provider_settings.open {
            root = root.child(self.render_provider_settings(cx));
        }
        root.capture_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| {
            if this.provider_settings.open {
                if event.keystroke.key == "escape" {
                    this.close_provider_settings(window, cx);
                    cx.stop_propagation();
                }
                return;
            }
            if this.settings.open {
                if event.keystroke.key == "escape" {
                    this.close_terminal_settings(window, cx);
                    cx.stop_propagation();
                }
                return;
            }
            // Official open-settings is Mod+comma. Capture at the app root so
            // PTY, command input and history-query focus share a reliable entry.
            let k = &event.keystroke;
            let settings_modifier = if cfg!(target_os = "macos") {
                k.modifiers.platform && !k.modifiers.control
            } else {
                k.modifiers.control && !k.modifiers.platform
            };
            if settings_modifier && !k.modifiers.alt && !k.modifiers.shift
                && k.key == "," && this.showing_terminal()
                && !this.add_dialog_open && this.auth_dialog_tab.is_none()
                && this.hostkey_pending.is_none()
            {
                this.open_terminal_settings(window, cx);
                cx.stop_propagation();
                return;
            }
            // This SDK still invokes raw capture after a stopped interceptor.
            // Do not let history arrows/fallback Enter handle that same key again.
            if this.completion.consumed_key.take().as_ref() == Some(&event.keystroke) {
                cx.stop_propagation();
                return;
            }
            let k = &event.keystroke;
            if k.modifiers.control
                && k.modifiers.shift
                && !k.modifiers.alt
                && k.key.eq_ignore_ascii_case("n")
                && this.showing_terminal()
                && !this.settings.open
                && !this.provider_settings.open
                && !this.add_dialog_open
                && this.auth_dialog_tab.is_none()
                && this.hostkey_pending.is_none()
            {
                this.open_connection_settings(window, cx);
                cx.stop_propagation();
                return;
            }
            this.handle_search_keys(event, window, cx);
            this.handle_history_keys(event, window, cx);
        }))
        .capture_key_up(cx.listener(|this, event: &KeyUpEvent, _, _| {
            if event.keystroke.key == "enter" {
                this.completion.enter_latch = false;
            }
        }))
        .on_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| {
            this.forward_unfocused_terminal_keys(event, window, cx);
        }))
    }
}

impl NativeApp {
    /// 材质服务：HWND 就绪后应用 DWM Acrylic；系统不支持时自动降级不透明并重绘。
    fn sync_window_material(&mut self, cx: &mut Context<Self>) {
        use omnipanel_ui::tokens::MaterialMode;
        let kind = crate::window_material::sync(
            crate::titlebar::WINDOW_TITLE,
            self.appearance.theme,
            self.effective_material,
        );
        match kind {
            crate::window_material::BackdropKind::Pending => {
                // 窗口尚未注册标题时下一帧重试，避免第一帧以透明底显示。
                cx.notify();
            }
            crate::window_material::BackdropKind::Unsupported
                if self.effective_material == MaterialMode::Acrylic =>
            {
                theme::set_material(MaterialMode::Opaque);
                self.effective_material = MaterialMode::Opaque;
                eprintln!("[native-material] fallback=opaque reason=unsupported");
                cx.notify();
            }
            _ => {}
        }
    }

    pub(super) fn apply_appearance(
        &mut self,
        settings: crate::appearance::AppearanceSettings,
        cx: &mut Context<Self>,
    ) {
        self.appearance = settings;
        self.effective_material = settings.material;
        crate::appearance::apply_runtime(settings, cx);
        if let Err(error) = crate::appearance::save(&self.data_root, settings) {
            eprintln!("[native-appearance] persist_failed: {error}");
        }
        eprintln!(
            "[native-appearance] applied theme={} material={} acrylic_intensity={}",
            settings.theme.as_str(),
            settings.material.as_str(),
            settings.intensity.as_str(),
        );
        cx.notify();
    }

    fn terminal_footer(&self, ssh_label: &str, cx: &App) -> String {
        if !self.showing_terminal() {
            return status_left(&self.live_workspace(ssh_label));
        }
        let connected = self.sessions.values().filter(|s| s.connected()).count();
        let total = self.sessions.len();
        let exit = self
            .term()
            .and_then(|s| s.prompt.last_exit_code)
            .map(|c| format!(" · 退出码 {c}"))
            .unwrap_or_default();
        let mode = self.term().map(|s| s.input_mode.zh_label()).unwrap_or("—");
        let ready = self
            .term()
            .map(|s| {
                if !s.connected() {
                    "未连接"
                } else if s.prompt.blocks_nl_ai() || s.alt_screen {
                    "PTY 忙碌"
                } else if s.pending.is_some() {
                    "待确认"
                } else if s.work_status.can_stop() {
                    "AI 处理中"
                } else {
                    "PTY Ready"
                }
            })
            .unwrap_or("未连接");
        let chars = if self
            .term()
            .is_some_and(|s| s.input_mode == TerminalInputMode::External)
        {
            self.command_input.read(cx).value().chars().count()
        } else {
            self.term()
                .map(|s| s.typed_line.chars().count())
                .unwrap_or(0)
        };
        format!("● {connected}/{total} · {ready} · {mode} · 输入{chars}{exit}")
    }

    fn render_sidebar(&self, cx: &mut Context<Self>) -> AnyElement {
        let terminal_active = self.module == ModuleKind::Terminal;

        div()
            .w(px(theme::SIDEBAR_W))
            .flex_shrink_0()
            .h_full()
            .flex()
            .flex_col()
            .items_center()
            .gap(px(theme::SP_2))
            .py(px(theme::SP_2))
            .bg(theme::bg_deeper())
            .border_r_1()
            .border_color(theme::border())
            .child(nav_button(
                "nav-terminal",
                NavIcon::Terminal,
                "终端",
                terminal_active,
                cx.listener(|this, _, window, cx| {
                    this.activate_module(ModuleKind::Terminal, window, cx)
                }),
            ))
            .children(
                [
                    ("nav-server", "server", "服务器 · 未迁移"),
                    ("nav-database", "database", "数据库 · 本终端交付未启用"),
                    ("nav-container", "box", "容器 · 未迁移"),
                    ("nav-storage", "server", "存储 · 未迁移"),
                    ("nav-files", "folder", "文件 · 未迁移"),
                    ("nav-cloud", "cloud", "云服务 · 未迁移"),
                    ("nav-package", "box", "扩展 · 未迁移"),
                    ("nav-monitor", "activity", "系统监控 · 未迁移"),
                    ("nav-device", "device", "设备 · 未迁移"),
                ]
                .into_iter()
                .map(|(id, icon, tip)| {
                    Button::new(id)
                        .ghost()
                        .compact()
                        .xsmall()
                        .w(px(30.))
                        .h(px(28.))
                        .icon(crate::terminal_toolbar::icon(icon).size(px(18.)))
                        .disabled(true)
                        .tooltip(tip)
                }),
            )
            .child(div().flex_1())
            .child(
                Button::new("nav-layout")
                    .ghost()
                    .compact()
                    .xsmall()
                    .icon(crate::terminal_toolbar::icon("layout"))
                    .disabled(true)
                    .tooltip("模块面板 · 未迁移"),
            )
            .child(
                Button::new("nav-user")
                    .ghost()
                    .compact()
                    .xsmall()
                    .icon(crate::terminal_toolbar::icon("user"))
                    .disabled(true)
                    .tooltip("账户 · 未迁移，不连接任何账户服务"),
            )
            .into_any_element()
    }

    fn render_topbar(&self) -> AnyElement {
        // 模块标题统一来自 `crate::modules` 的注册表（与侧栏/命令面板同源）。
        let title = match self.module {
            ModuleKind::Terminal => crate::modules::title_or(
                omnipanel_mod_terminal::TERMINAL_MODULE_ID,
                "终端",
            ),
            ModuleKind::Database => crate::modules::title_or(crate::modules::DATABASE_MODULE_ID, "数据库"),
        };
        topbar(title, "OmniPanel").into_any_element()
    }

    fn open_connection_settings(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.auth_dialog_tab.is_some() || self.hostkey_pending.is_some() {
            return;
        }
        self.add_dialog_open = true;
        self.toolbar_menu_open = false;
        self.add_name_input
            .read(cx)
            .focus_handle(cx)
            .focus(window, cx);
        cx.notify();
    }

    fn render_session_header(&self, cx: &mut Context<Self>) -> AnyElement {
        let header = match self.module {
            ModuleKind::Terminal => "会话",
            ModuleKind::Database => "数据库",
        };
        let mut header_row = div()
            .h(px(theme::TABBAR_H))
            .px(px(theme::SP_2))
            .flex()
            .flex_row()
            .items_center()
            .gap(px(theme::SP_2))
            .border_b_1()
            .border_color(theme::border())
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .text_size(px(theme::FONT_SIZE_SM))
                    .text_color(theme::muted())
                    .child(header),
            );
        if self.module == ModuleKind::Terminal {
            header_row = header_row.child(
                div()
                    .id("session-add-wrap")
                    .on_double_click(|_, _, cx| cx.stop_propagation())
                    .child(
                        Button::new("open-add-connection")
                            .debug_selector(|| "open-add-connection".into())
                            .min_w(px(28.))
                            .h(px(24.))
                            .flex_shrink_0()
                            .compact()
                            .xsmall()
                            .text_size(px(theme::FONT_SIZE_SM))
                            .ghost()
                            .label("＋")
                            .tooltip("新建本地终端 / SSH连接")
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.open_connection_settings(window, cx);
                            })),
                    ),
            );
        }
        header_row.into_any_element()
    }

    fn shutdown_sessions(&mut self, cx: &mut Context<Self>) {
        // Synchronously close approval slots before disconnecting. Never approve
        // pending work just because the window is closing, including Alt+F4.
        for tab in self.workspace.tabs() {
            self.tasks.close_tab(&format!("{}", tab.id));
        }
        let ids: Vec<_> = self.sessions.keys().copied().collect();
        for id in ids {
            if let Some(sess) = self.sessions.get_mut(&id) {
                eprintln!(
                    "[native-window-close] tab={id} request={:?} cancel_ai={} close_unapproved_slot={} disconnect_requested=true",
                    sess.ai_request,
                    sess.ai_cancel.is_some(),
                    sess.approval_slot.is_some()
                );
                if let Some(token) = sess.ai_cancel.take() {
                    token.cancel();
                }
                if let Some(slot) = sess.approval_slot.take() {
                    slot.close_unapproved();
                }
                if let Some(req) = sess.ai_request {
                    self.pty_bridge.abort_session(
                        &format!("{id}"),
                        CaptureOutcome::TabClosed {
                            session_id: format!("{id}"),
                            request_id: req,
                        },
                    );
                }
            }
            self.drop_terminal_session(id);
        }
        self.pending_query = None;
        cx.notify();
    }

    fn render_titlebar(&self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let owner = cx.entity().downgrade();
        let dispatch: crate::titlebar::Dispatch = std::rc::Rc::new(move |action, window, cx| {
            use crate::titlebar::WindowAction;
            eprintln!(
                "[native-window-action] epoch_ms={} action={action:?} maximized_before={} bounds_before={:?}",
                std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_millis(),
                window.is_maximized(),
                window.window_bounds()
            );
            match action {
                WindowAction::Move => {
                    #[cfg(target_os = "windows")]
                    {
                        if !crate::titlebar::begin_window_move(window) {
                            window.start_window_move();
                        }
                    }
                    #[cfg(not(target_os = "windows"))]
                    window.start_window_move();
                }
                WindowAction::ToggleMaximize => {
                    if let Err(error) = crate::window_zoom::toggle(window) {
                        eprintln!("[native-window-zoom] failed: {error:#}");
                    }
                }
                WindowAction::Minimize => window.minimize_window(),
                WindowAction::Close => {
                    let _ = owner.update(cx, |this, cx| this.shutdown_sessions(cx));
                    window.remove_window();
                }
            }
        });
        let client = matches!(window.window_decorations(), Decorations::Client { .. });
        crate::titlebar::bar(
            self.render_session_header(cx),
            self.render_tabs(cx),
            client,
            dispatch,
            window,
            cx,
        )
    }

    fn render_rail(&self, cx: &mut Context<Self>, ssh_label: &str) -> AnyElement {
        let _ = ssh_label;
        let mut body = div()
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .px(px(2.))
            .gap(px(0.));
        match self.module {
            ModuleKind::Terminal => {
                let tabs: Vec<_> = self
                    .workspace
                    .visible_in(WorkspaceModule::Terminal)
                    .into_iter()
                    .cloned()
                    .collect();
                let n = tabs.len();
                // Visible route outside the CSD hit region: never require guessing a tiny +.
                body = body.child(
                    Button::new("new-ssh-visible")
                        .debug_selector(|| "new-ssh-visible".into())
                        .compact()
                        .label("新建 SSH…")
                        .tooltip("新建会话 / SSH配置 · Ctrl+Shift+N · 保存不连接")
                        .w_full()
                        .h(px(30.))
                        .flex_shrink_0()
                        .on_click(cx.listener(|this, _, window, cx| {
                            this.open_connection_settings(window, cx)
                        })),
                );
                body = body.child(
                    div()
                        .id("fixture-session-group")
                        .h(px(25.))
                        .flex_shrink_0()
                        .flex()
                        .items_center()
                        .gap(px(6.))
                        .px(px(6.))
                        .cursor_pointer()
                        .hover(|d| d.bg(theme::surface_hover()))
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.sessions_expanded = !this.sessions_expanded;
                            cx.notify();
                        }))
                        .child(if self.sessions_expanded { "⌄" } else { "›" })
                        .child(div().text_color(theme::muted()).child("▣"))
                        .child(div().flex_1().child(if self.fixture_port.is_some() {
                            "测试模式 · SSH会话"
                        } else {
                            "终端会话"
                        }))
                        .child(
                            div()
                                .px(px(5.))
                                .rounded(px(6.))
                                .bg(theme::surface_active())
                                .text_size(px(theme::FONT_SIZE_XS))
                                .text_color(theme::muted())
                                .child(format!("{n}")),
                        ),
                );
                let active = self.active_id();
                for tab in tabs.into_iter().filter(|_| self.sessions_expanded) {
                    let id = tab.id;
                    let selected = active == Some(id);
                    let connected = self
                        .sessions
                        .get(&id)
                        .map(|s| s.connected())
                        .unwrap_or(false);
                    let meta = if selected { "now" } else { "" };
                    body = body.child(session_tree_item(
                        format!("{id}"),
                        tab.title(),
                        meta,
                        selected,
                        connected,
                        cx.listener(move |this, _, window, cx| {
                            this.select_tab(id, window, cx);
                        }),
                    ));
                }
                for record in self
                    .connections
                    .all()
                    .iter()
                    .filter(|r| r.kind == ConnectionKind::Ssh)
                {
                    let id = record.id.clone();
                    body = body.child(session_tree_item(
                        format!("saved-{}", record.id),
                        format!("SSH · {}", record.name),
                        "配置",
                        false,
                        false,
                        cx.listener(move |this, _, window, cx| {
                            this.open_or_focus_connection(&id, window, cx)
                        }),
                    ));
                }
            }
            ModuleKind::Database => {
                body = body.child(rail_item(
                    FIXTURE_SQLITE_ID,
                    "夹具 SQLite",
                    "本地测试",
                    self.selected_connection == FIXTURE_SQLITE_ID,
                    cx.listener(|this, _, window, cx| {
                        this.selected_connection = FIXTURE_SQLITE_ID.into();
                        this.activate_module(ModuleKind::Database, window, cx);
                    }),
                ));
                if self.tables.is_empty() {
                    body = body.child(
                        div()
                            .text_size(px(theme::FONT_SIZE_SM))
                            .text_color(theme::muted())
                            .child("没有表"),
                    );
                }
                for name in &self.tables {
                    let selected = !self.query_mode
                        && self.current_table == *name
                        && self.module == ModuleKind::Database;
                    let label = name.clone();
                    let meta = if name == "items" {
                        "100000 行"
                    } else {
                        "20 行"
                    };
                    body = body.child(rail_item(
                        name.clone(),
                        name.clone(),
                        meta,
                        selected,
                        cx.listener(move |this, _, window, cx| {
                            this.open_table_tab(&label, window, cx);
                        }),
                    ));
                }
            }
        }

        div()
            .id("session-tree")
            .track_focus(&self.tree_focus)
            .tab_index(0)
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, window, cx| {
                    this.tree_focus.focus(window, cx);
                }),
            )
            .on_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| {
                if this.module != ModuleKind::Terminal {
                    return;
                }
                match event.keystroke.key.as_str() {
                    "left" => this.sessions_expanded = false,
                    "right" => this.sessions_expanded = true,
                    "up" | "down" | "home" | "end" => {
                        let tabs = this.workspace.visible_in(WorkspaceModule::Terminal);
                        if tabs.is_empty() {
                            return;
                        }
                        let current = tabs
                            .iter()
                            .position(|t| Some(t.id) == this.active_id())
                            .unwrap_or(0);
                        let next = match event.keystroke.key.as_str() {
                            "up" => current.saturating_sub(1),
                            "home" => 0,
                            "end" => tabs.len() - 1,
                            _ => (current + 1).min(tabs.len() - 1),
                        };
                        let id = tabs[next].id;
                        this.select_tab(id, window, cx);
                        this.tree_focus.focus(window, cx);
                    }
                    "enter" | "escape" => this.restore_terminal_key_focus(window, cx),
                    _ => return,
                }
                cx.stop_propagation();
                cx.notify();
            }))
            .w(px(theme::RESOURCE_RAIL_W))
            .flex_shrink_0()
            .h_full()
            .flex()
            .flex_col()
            .bg(theme::bg())
            .border_r_1()
            .border_color(theme::border())
            .child(body)
            .into_any_element()
    }
}

impl NativeApp {
    fn render_workspace(
        &self,
        cx: &mut Context<Self>,
        showing_terminal: bool,
        connected: bool,
        error_line: SharedString,
    ) -> AnyElement {
        let toolbar = self.render_toolbar(cx, showing_terminal, connected);
        let content = if showing_terminal {
            self.render_terminal_pane(cx, connected)
        } else {
            let mut pane = div().flex().flex_col().flex_1().w_full().min_h_0();
            if !error_line.is_empty() {
                pane = pane.child(error_banner(error_line.clone()));
            }
            pane.child(
                div().flex_1().min_h_0().child(
                    DataTable::new(&self.table)
                        .stripe(true)
                        .bordered(true)
                        .accessibility_label("SQLite fixture page"),
                ),
            )
            .into_any_element()
        };

        div()
            .flex()
            .flex_col()
            .flex_1()
            .min_w_0()
            .min_h_0()
            .bg(theme::workspace_bg())
            .overflow_hidden()
            .child(toolbar)
            .child(content)
            .into_any_element()
    }

    fn stop_document_drag(&mut self, id: TabId) {
        if let Some(s) = self.sessions.get(&id) {
            s.document.selection.borrow_mut().dragging = false;
        }
        self.document_drag_task = None;
    }
    fn extend_document_drag(&mut self, id: TabId, point: Point<Pixels>, cx: &mut Context<Self>) {
        if self.active_id() != Some(id) {
            self.stop_document_drag(id);
            return;
        }
        let range = self.sessions.get(&id).and_then(|s| {
            let mut selection = s.document.selection.borrow_mut();
            if selection.extend(point) {
                Some(selection.range(crate::document_selection::LIVE_BLOCK))
            } else {
                None
            }
        });
        if let Some(range) = range {
            self.terminal.update(cx, |t, cx| {
                t.set_document_range(range);
                cx.notify();
            });
            cx.notify();
        }
    }
    fn start_document_drag(&mut self, cx: &mut Context<Self>) {
        let Some(id) = self.active_id() else {
            return;
        };
        self.document_drag_task = Some(crate::document_selection::spawn_drag_timer(
            cx,
            move |this, cx| {
                if this.active_id() != Some(id) {
                    return false;
                }
                let Some(s) = this.sessions.get(&id) else {
                    return false;
                };
                if s.alt_screen || s.prompt.blocks_nl_ai() {
                    return false;
                }
                let selection = s.document.selection.borrow();
                if !selection.dragging {
                    return false;
                }
                let delta = selection.auto_scroll_delta();
                let pointer = selection.pointer;
                drop(selection);
                if delta != 0. {
                    s.document
                        .selection
                        .borrow_mut()
                        .edge_tick(&s.document_scroll);
                    if let Some(p) = pointer {
                        this.extend_document_drag(id, p, cx);
                    }
                    cx.notify();
                }
                true
            },
        ));
    }

    fn render_terminal_pane(&self, cx: &mut Context<Self>, connected: bool) -> AnyElement {
        let sess = self.term();
        let tui = sess
            .map(|s| tui_takes_full_pane(s.alt_screen, s.prompt.blocks_nl_ai()))
            .unwrap_or(false);
        let terminal = self.terminal.clone();
        let measure_terminal = terminal.clone();
        // One bounded viewport owns geometry. No child can contribute its
        // intrinsic grid height to the workspace or push chrome off screen.
        let command_bar = sess.map(|s| s.input_mode) == Some(TerminalInputMode::External);
        let mut viewport = div()
            .absolute()
            .top(if self.search.open { px(62.) } else { px(0.) })
            .left_0()
            .right_0()
            .bottom(if command_bar { px(42.) } else { px(0.) })
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .w_full()
            .overflow_hidden()
            .bg(theme::term_surface_inner());
        if !connected {
            let record = sess.and_then(|s| self.connections.get(&s.connection_id));
            let ssh = record.is_some_and(|r| {
                matches!(r.kind, ConnectionKind::Ssh | ConnectionKind::SshLoopback)
            });
            let connecting = sess.is_some_and(|s| s.connecting);
            let target = record
                .map(|r| {
                    if ssh {
                        format!(
                            "{} · {}@{}:{}",
                            r.name,
                            r.username.as_deref().unwrap_or(""),
                            r.host.as_deref().unwrap_or(""),
                            r.port.unwrap_or(22)
                        )
                    } else {
                        "本地 shell PTY".into()
                    }
                })
                .unwrap_or_else(|| "当前终端".into());
            viewport = viewport.child(
                div()
                    .flex_shrink_0()
                    .w_full()
                    .px(px(12.))
                    .py(px(8.))
                    .bg(theme::bg())
                    .border_b_1()
                    .border_color(theme::border())
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(px(8.))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .child(div().text_size(px(12.)).truncate().child(target))
                            .child(div().text_size(px(11.)).text_color(theme::muted()).child(
                                if connecting {
                                    "正在连接；可取消，未认证前不会开启 shell"
                                } else if ssh {
                                    "仅保存配置不会连接。点击右侧按钮，输入本次认证并确认主机指纹。"
                                } else {
                                    "会话未连接；历史不会因重连被删除。"
                                },
                            )),
                    )
                    .child(
                        crate::terminal_controls::action_button(
                            "terminal-empty-connect",
                            if connecting {
                                "取消连接"
                            } else if ssh {
                                "连接 SSH…"
                            } else {
                                "连接本地终端"
                            },
                            true,
                            cx,
                        )
                        .debug_selector(|| "terminal-empty-connect".into())
                        .on_click(cx.listener(|this, _, window, cx| {
                            if this.term().is_some_and(|s| s.connecting) {
                                this.disconnect(cx);
                            } else {
                                this.connect(window, cx);
                            }
                        })),
                    ),
            );
        }
        if !connected
            && sess.is_none_or(|s| {
                s.document.blocks.is_empty() && s.vt.snapshot().plain_text().trim().is_empty()
            })
        {
            viewport = viewport.child(empty_state(
                "未连接",
                "连接本地终端，或选择明确配置的SSH目标。",
            ));
        } else if tui {
            // Fullscreen VT is deliberately OUTSIDE the document scroller.
            viewport = viewport.child(div().flex_1().min_h_0().w_full().child(terminal));
        } else {
            let session = sess.unwrap();
            let mut flow = div()
                .id(ElementId::Name(
                    format!("terminal-document-{}", self.active_id().unwrap()).into(),
                ))
                .flex()
                .flex_col()
                .w_full()
                .h_full()
                .min_h_0()
                .overflow_y_scroll()
                .track_scroll(&session.document_scroll);
            session.document.selection.borrow_mut().begin_frame();
            session
                .document
                .selection
                .borrow_mut()
                .geometry
                .retain(|key, _| {
                    *key == crate::document_selection::LIVE_BLOCK
                        || session
                            .document
                            .blocks
                            .get(*key / 64)
                            .is_some_and(|b| matches!(b, DocumentBlock::Pty(_)))
                });
            let mut content = div().flex().flex_col().w_full().flex_shrink_0();
            for (block_id, block) in session.document.blocks.iter().enumerate() {
                let block_id = crate::document_selection::block_key(block_id);
                content = match block {
                    DocumentBlock::Pty(snapshot) => {
                        let snapshot = crate::terminal_document::reflow_history(
                            snapshot,
                            session.term_cols as usize,
                        );
                        let selected = session.document.selection.borrow().range(block_id);
                        let geometry = session.document.selection.clone();
                        let cell_width = self.typography.cell_width;
                        let cell_height = self.typography.cell_height;
                        let unit_id = format!("pty-{}", block_id / 64);
                        let search_cells = if self.search.open {
                            self.current_search_cells(&unit_id)
                        } else {
                            Vec::new()
                        };
                        let current = self.search.current_id.as_deref() == Some(unit_id.as_str());
                        content.child(
                            div()
                                .id(ElementId::Name(unit_id.clone().into()))
                                .debug_selector({
                                    let id = unit_id.clone();
                                    move || id.clone()
                                })
                                .px(px(theme::SP_2))
                                .flex_shrink_0()
                                .when(current, |d| d.bg(theme::term_search_bg()))
                                .child(
                                    div()
                                        .relative()
                                        .child(render_vt_rows_highlighted(
                                            &snapshot,
                                            selected,
                                            &search_cells,
                                            &self.typography,
                                        ))
                                        .child(self.register_search_bounds(unit_id))
                                        .child(
                                            canvas(
                                                move |bounds, _, _| {
                                                    geometry.borrow_mut().register(
                                                        block_id,
                                                        crate::document_selection::Geometry {
                                                            bounds,
                                                            snapshot: snapshot.clone(),
                                                            cell_width,
                                                            cell_height,
                                                        },
                                                    );
                                                },
                                                |_, _, _, _| {},
                                            )
                                            .absolute()
                                            .inset_0()
                                            .size_full(),
                                        ),
                                ),
                        )
                    }
                    DocumentBlock::Ai(index) => {
                        let unit_id = format!("ai-{}", block_id / 64);
                        let current = self.search.current_id.as_deref() == Some(unit_id.as_str());
                        content.child(
                            div()
                                .id(ElementId::Name(unit_id.clone().into()))
                                .debug_selector({
                                    let id = unit_id.clone();
                                    move || id.clone()
                                })
                                .relative()
                                .flex_shrink_0()
                                .when(current, |d| d.bg(theme::term_search_bg()))
                                .child(self.render_ai_card(*index, block_id, cx))
                                .child(self.register_search_bounds(unit_id)),
                        )
                    }
                    DocumentBlock::Followup(index) => {
                        let unit_id = format!("followup-{}", block_id / 64);
                        let current = self.search.current_id.as_deref() == Some(unit_id.as_str());
                        content.child(
                            div()
                                .id(ElementId::Name(unit_id.clone().into()))
                                .debug_selector({
                                    let id = unit_id.clone();
                                    move || id.clone()
                                })
                                .relative()
                                .flex_shrink_0()
                                .when(current, |d| d.bg(theme::term_search_bg()))
                                .child(self.render_turn_followup(*index, block_id, cx))
                                .child(self.register_search_bounds(unit_id)),
                        )
                    }
                };
            }
            let live_current = self.search.current_id.as_deref() == Some("live");
            content = content.child(
                div()
                    .id("feed-search-live")
                    .debug_selector(|| "live".into())
                    .relative()
                    .flex_shrink_0()
                    .when(live_current, |d| d.bg(theme::term_search_bg()))
                    .child(terminal)
                    .child(self.register_search_bounds("live".into())),
            );
            let scroll = session.document_scroll.clone();
            let metrics = session.document.scroll_metrics.clone();
            let tab_id = self.active_id().unwrap();
            let owner = cx.entity().downgrade();
            let drag_geometry = session.document.selection.clone();
            flow = flow.relative()
                .child(content)
                .child(canvas(move |_,_,_| {
                    // Absolute children move with scroll content. The handle
                    // owns the fixed viewport, not that child canvas bounds.
                    drag_geometry.borrow_mut().viewport=Some(scroll.bounds());
                    let values = ((scroll.offset().y / px(1.)).round() as i32, (scroll.max_offset().y / px(1.)).round() as i32);
                    if metrics.get() != Some(values) {
                        metrics.set(Some(values));
                        eprintln!("[terminal-document-scroll] tab={tab_id} offset_y={} max_y={} overflow={}", values.0, values.1, values.1 > 0);
                    }
                }, move |_,_,window,_| {
                    let owner_move=owner.clone();
                    window.on_mouse_event(move |event:&MouseMoveEvent,phase,_,cx| {
                        if phase==DispatchPhase::Capture { let _=owner_move.update(cx,|this,cx| if event.pressed_button==Some(MouseButton::Left) {this.extend_document_drag(tab_id,event.position,cx)} else {this.stop_document_drag(tab_id)}); }
                    });
                    let owner_up=owner.clone();
                    window.on_mouse_event(move |_:&MouseUpEvent,phase,_,cx| {
                        if phase==DispatchPhase::Capture { let _=owner_up.update(cx,|this,cx| {this.stop_document_drag(tab_id);this.maybe_copy_on_select(cx);cx.notify();}); }
                    });
                }).absolute().inset_0().size_full())
                .on_mouse_down(MouseButton::Left, cx.listener(|this, event: &MouseDownEvent, window, cx| {
                    let started = this.term().is_some_and(|s| s.document.selection.borrow_mut().begin(event.position));
                    if started { this.start_document_drag(cx); this.terminal.focus_handle(cx).focus(window,cx); cx.notify(); }
                }))
                .on_click(cx.listener(|this, _, window, cx| {
                    this.restore_terminal_key_focus(window, cx);
                }));
            viewport = viewport.child(flow);
        }
        viewport = viewport.child(
            canvas(
                move |bounds, _, app| {
                    measure_terminal.update(app, |view, cx| view.measure_viewport(bounds, cx));
                },
                |_, _, _, _| {},
            )
            .absolute()
            .inset_0()
            .size_full(),
        );
        let mut pane = div()
            .relative()
            .flex()
            .flex_col()
            .flex_1()
            .w_full()
            .min_h_0()
            .overflow_hidden()
            .bg(theme::term_bg());
        if self.search.open {
            pane = pane.child(self.render_search_bar(cx));
        }
        pane = pane.child(viewport);
        if self.completion.open
            && self.command_bar_ready()
            && !self.history.open
            && !self.search.open
        {
            pane = pane.child(self.render_completion(cx));
        }
        if command_bar {
            pane = pane.child(
                div()
                    .absolute()
                    .left_0()
                    .right_0()
                    .bottom_0()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(px(theme::SP_2))
                    .px(px(theme::SP_2))
                    .py(px(theme::SP_1))
                    .flex_shrink_0()
                    .h(px(42.))
                    .border_t_1()
                    .border_color(theme::border())
                    .bg(theme::surface())
                    .child(
                        div()
                            .id("commandbar-field")
                            .debug_selector(|| "commandbar-field".into())
                            .flex_1()
                            .min_w_0()
                            .child(Input::new(&self.command_input).id("commandbar-input")),
                    )
                    .child(
                        crate::terminal_controls::action_button(
                            "ai-send",
                            match omnipanel_app_core::commandbar::commandbar_intent(
                                &self.command_input.read(cx).value(),
                            ) {
                                omnipanel_app_core::commandbar::CommandBarIntent::Shell(_) => {
                                    "执行 Shell"
                                }
                                omnipanel_app_core::commandbar::CommandBarIntent::Plan(_) => {
                                    "计划未迁移"
                                }
                                _ => "请求 AI",
                            },
                            true,
                            cx,
                        )
                        .debug_selector(|| "commandbar-submit".into())
                        .disabled(!self.command_bar_ready() || self.completion.open)
                        .on_click(cx.listener(|this, _, window, cx| {
                            this.submit_command_bar(window, cx);
                            this.restore_terminal_key_focus(window, cx);
                        })),
                    ),
            );
        }
        pane.into_any_element()
    }

    /// Official-style inline cards in the terminal stream (not a right chat,
    /// and not a fixed overlay that covers PTY rows).
    fn render_ai_card(&self, index: usize, block: usize, cx: &mut Context<Self>) -> AnyElement {
        let Some(session) = self.term() else {
            return div().into_any_element();
        };
        let id = self.active_id();
        let Some(turn) = session.ai_timeline.get(index) else {
            return div().into_any_element();
        };
        let scope = crate::document_selection::SelectionScope {
            selection: session.document.selection.clone(),
            key: block,
        };
        let live = index + 1 == session.ai_timeline.len();
        let status = session.work_status;
        let still_thinking = status == WorkStatus::Thinking || status == WorkStatus::Streaming;
        let mut stack = div()
            .w_full()
            .max_w(px(570.))
            .flex()
            .flex_col()
            .flex_shrink_0()
            .gap(px(6.))
            .px(px(theme::SP_3))
            .py(px(4.));

        if live && (status.can_stop() || status.can_retry()) {
            let mut tools = div().flex().flex_row().items_center().gap(px(theme::SP_2));
            if status.can_stop() {
                tools = tools.child(
                    Button::new("ai-stop")
                        .compact()
                        .xsmall()
                        .text_size(px(theme::FONT_SIZE_SM))
                        .label("停止")
                        .tab_stop(false)
                        .on_click(cx.listener(move |this, _, window, cx| {
                            if let Some(id) = id {
                                this.cancel_ai(id, cx);
                            }
                            this.restore_terminal_key_focus(window, cx);
                        })),
                );
            }
            if status.can_retry() {
                tools = tools.child(
                    Button::new("ai-retry")
                        .compact()
                        .xsmall()
                        .text_size(px(theme::FONT_SIZE_SM))
                        .label("重试")
                        .tab_stop(false)
                        .on_click(cx.listener(move |this, _, window, cx| {
                            if let Some(id) = id {
                                this.retry_ai(id, cx);
                            }
                            this.restore_terminal_key_focus(window, cx);
                        })),
                );
            }
            stack = stack.child(tools);
        }

        let label = turn.thinking_label(live && still_thinking);
        if !turn.user_text.is_empty() && !turn.user_echoed {
            // User intent is a semantic event, NOT a fake shell prompt.
            stack = stack.child(
                div()
                    .font_family(theme::MONO_FONT)
                    .text_color(theme::fg())
                    .child(scope.label(0, turn.user_text.clone())),
            );
        }
        if let Some(notice) = &turn.notice {
            stack = stack.child(
                div()
                    .debug_selector(|| "terminal-ai-unconfigured-notice".into())
                    .text_color(theme::muted())
                    .text_size(px(theme::FONT_SIZE_SM))
                    .border_l_2()
                    .border_color(theme::accent())
                    .pl(px(8.))
                    .child(scope.label(5, notice.clone())),
            );
        }
        if !label.is_empty() {
            stack = stack.child(self.render_thinking_row(
                label,
                &turn.thinking,
                turn.thinking_expanded,
                Some(index),
                Some(&scope),
                cx,
            ));
        }
        let reply = if turn.command.is_some() { &turn.preface } else { &turn.followup };
        if !reply.is_empty() {
            stack = stack.child(
                div().debug_selector(|| "ai-body".into())
                    .w_full().min_w_0().line_height(px(20.))
                    .text_color(theme::fg())
                    .child(scope.label(6, reply.clone())),
            );
        }
        if let Some(cmd) = turn.command.as_ref() {
            let pending_live = live && session.pending.as_ref().is_some_and(|p| p.command == *cmd);
            if pending_live {
                stack = stack.child(self.render_confirm_card(
                    session.pending.as_ref().unwrap(),
                    true,
                    Some(&scope),
                    cx,
                ));
            } else {
                stack = stack.child(crate::terminal_controls::static_card_selectable(
                    turn,
                    Some(&scope),
                ));
            }
        }
        stack.into_any_element()
    }

    fn render_thinking_row(
        &self,
        label: &str,
        thinking: &str,
        expanded: bool,
        turn_idx: Option<usize>,
        scope: Option<&crate::document_selection::SelectionScope>,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let mut row = div()
            .flex()
            .flex_row()
            .items_center()
            .gap(px(theme::SP_2))
            .px(px(theme::SP_2))
            .py(px(theme::SP_1))
            .rounded(px(theme::RADIUS))
            .border_1()
            .border_color(theme::think_border())
            .bg(theme::think_bg())
            .child(
                div()
                    .text_color(theme::accent())
                    .text_size(px(theme::FONT_SIZE_SM))
                    .child("◉"),
            )
            .child(
                div()
                    .flex_1()
                    .text_size(px(theme::FONT_SIZE_SM))
                    .text_color(theme::accent())
                    .child(crate::document_selection::label(
                        scope,
                        1,
                        label.to_string(),
                    )),
            );
        if !thinking.is_empty() {
            let idx = turn_idx;
            row = row.child(
                Button::new(format!("think-toggle-{}", idx.unwrap_or(999)))
                    .compact()
                    .xsmall()
                    .text_size(px(theme::FONT_SIZE_SM))
                    .compact()
                    .xsmall()
                    .text_size(px(theme::FONT_SIZE_SM))
                    .ghost()
                    .label(if expanded { "收起" } else { "展开" })
                    .tab_stop(false)
                    .on_click(cx.listener(move |this, _, window, cx| {
                        if let Some(sess) = this.term_mut() {
                            if let Some(i) = idx {
                                if let Some(turn) = sess.ai_timeline.get_mut(i) {
                                    turn.thinking_expanded = !turn.thinking_expanded;
                                }
                            }
                        }
                        this.restore_terminal_key_focus(window, cx);
                        cx.notify();
                    })),
            );
        }
        let mut wrap = div().flex().flex_col().gap(px(theme::SP_1)).child(row);
        if expanded && !thinking.is_empty() {
            wrap = wrap.child(
                div()
                    .px(px(theme::SP_2))
                    .text_size(px(theme::FONT_SIZE_SM))
                    .text_color(theme::muted())
                    .child(crate::document_selection::label(
                        scope,
                        2,
                        thinking.to_string(),
                    )),
            );
        }
        wrap.into_any_element()
    }

    fn render_confirm_card(
        &self,
        pending: &omnipanel_app_core::ai::PendingCommand,
        interactive: bool,
        scope: Option<&crate::document_selection::SelectionScope>,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let id = self.active_id();
        let confirm = pending
            .second_confirm_label
            .clone()
            .unwrap_or_else(|| "确认执行".into());
        let mut actions = div()
            .flex()
            .flex_row()
            .items_center()
            .gap(px(theme::SP_2))
            .child(
                div()
                    .max_w(px(320.))
                    .min_w_0()
                    .font_family(theme::MONO_FONT)
                    .text_size(px(theme::FONT_SIZE))
                    .text_color(theme::fg())
                    .px(px(theme::SP_2))
                    .py(px(theme::SP_1))
                    .rounded(px(theme::RADIUS))
                    .bg(theme::code_bg())
                    .child(crate::document_selection::label(
                        scope,
                        4,
                        pending.command.clone(),
                    )),
            );
        if interactive {
            if pending.dangerous {
                actions = actions.child(
                    Button::new("ai-confirm-danger")
                        .compact()
                        .xsmall()
                        .text_size(px(theme::FONT_SIZE_SM))
                        .danger()
                        .label(confirm)
                        .tab_stop(false)
                        .on_click(cx.listener(move |this, _, window, cx| {
                            if let Some(id) = id {
                                this.apply_approval(id, ApprovalDecision::ConfirmDanger, cx);
                            }
                            this.restore_terminal_key_focus(window, cx);
                        })),
                );
            }
            actions = actions
                .child(
                    crate::terminal_controls::action_button("ai-approve", "同意并执行", true, cx)
                        .debug_selector(|| "ai-approve".into())
                        .tab_stop(false)
                        .on_click(cx.listener(move |this, _, window, cx| {
                            if let Some(id) = id {
                                this.apply_approval(id, ApprovalDecision::Approve, cx);
                            }
                            this.restore_terminal_key_focus(window, cx);
                        })),
                )
                .child(
                    crate::terminal_controls::action_button("ai-cancel", "取消", false, cx)
                        .debug_selector(|| "ai-cancel".into())
                        .tab_stop(false)
                        .on_click(cx.listener(move |this, _, window, cx| {
                            if let Some(id) = id {
                                this.apply_approval(id, ApprovalDecision::Cancel, cx);
                            }
                            this.restore_terminal_key_focus(window, cx);
                        })),
                );
        }
        crate::terminal_controls::pending_card(actions)
    }

    fn render_confirm_card_static(&self, turn: &AiTimelineTurn) -> AnyElement {
        crate::terminal_controls::static_card(turn)
    }

    fn render_turn_followup(
        &self,
        index: usize,
        block: usize,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let Some(turn) = self.term().and_then(|s| s.ai_timeline.get(index)) else {
            return div().into_any_element();
        };
        let Some(tab_id) = self.active_id() else {
            return div().into_any_element();
        };
        let toggle = crate::terminal_controls::execution_details_button(format!(
            "result-details-{tab_id}-{index}"
        ))
        .on_click(cx.listener(move |this, _, window, cx| {
            if let Some(turn) = this
                .sessions
                .get_mut(&tab_id)
                .and_then(|s| s.ai_timeline.get_mut(index))
            {
                turn.details_expanded = !turn.details_expanded;
            }
            this.restore_terminal_key_focus(window, cx);
            cx.notify();
        }));
        let scope = crate::document_selection::SelectionScope {
            selection: self.term().unwrap().document.selection.clone(),
            key: block,
        };
        let result = crate::terminal_controls::execution_result_selectable(
            turn,
            toggle,
            format!("execution-details-{tab_id}-{index}"),
            Some(&scope),
        );
        div().flex().flex_col().flex_shrink_0().min_w_0()
            .child(result)
            .when(!turn.followup.is_empty(), |d| d.child(
                div().debug_selector(|| "ai-body-after-tool".into())
                    .mx(px(theme::SP_3)).max_w(px(546.)).min_w_0()
                    .line_height(px(20.)).text_color(theme::fg())
                    .child(scope.label(6, turn.followup.clone()))
            )).into_any_element()
    }

    fn connection_sheet(&self, id: &'static str, sheet: AnyElement) -> AnyElement {
        div()
            .id(id)
            .absolute()
            .inset_0()
            .top(px(30.))
            .flex()
            .items_center()
            .justify_center()
            .bg(dim_scrim())
            // Modal consumes outside events: never paste a password into PTY.
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .child(
                div()
                    .w(px(440.))
                    .max_h(px(510.))
                    .overflow_hidden()
                    .bg(theme::surface_elevated())
                    .border_1()
                    .border_color(theme::border())
                    .rounded(px(6.))
                    .p(px(16.))
                    .child(sheet),
            )
            .into_any_element()
    }

    fn render_add_connection_dialog(&self, cx: &mut Context<Self>) -> AnyElement {
        let sheet = div()
            .flex()
            .flex_col()
            .gap(px(8.))
            .on_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| {
                if event.keystroke.key == "escape" {
                    this.add_dialog_open = false;
                    this.restore_terminal_key_focus(window, cx);
                    cx.notify();
                    cx.stop_propagation();
                }
            }))
            .child("新建会话 / SSH配置")
            .child(
                crate::terminal_controls::action_button("new-local", "新建本地终端", false, cx)
                    .disabled(self.fixture_port.is_some())
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.add_dialog_open = false;
                        this.open_terminal_tab(LOCAL_SHELL_ID, window, cx);
                    })),
            )
            .child(
                div()
                    .text_size(px(11.))
                    .text_color(theme::muted())
                    .child("SSH只保存非秘密配置；密码/PEM/口令均不保存。连接由后续明确操作发起。"),
            )
            .child(field_block(
                "名称",
                Input::new(&self.add_name_input).id("ssh-add_name-field"),
            ))
            .child(field_block(
                "主机",
                Input::new(&self.add_host_input).id("ssh-add_host-field"),
            ))
            .child(field_block(
                "端口",
                Input::new(&self.add_port_input).id("ssh-add_port-field"),
            ))
            .child(field_block(
                "用户名",
                Input::new(&self.add_user_input).id("ssh-add_user-field"),
            ))
            .child(
                Button::new("ssh-auth-kind")
                    .compact()
                    .label(if self.add_auth_key {
                        "认证：私钥PEM（不读文件）"
                    } else {
                        "认证：密码"
                    })
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.add_auth_key = !this.add_auth_key;
                        cx.notify();
                    })),
            )
            .child(
                div()
                    .flex()
                    .gap(px(8.))
                    .child(
                        crate::terminal_controls::action_button(
                            "ssh-save-cancel",
                            "取消",
                            false,
                            cx,
                        )
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.add_dialog_open = false;
                            cx.notify();
                        })),
                    )
                    .child(
                        crate::terminal_controls::action_button(
                            "ssh-save",
                            "保存配置（不连接）",
                            true,
                            cx,
                        )
                        .debug_selector(|| "ssh-save".into())
                        .on_click(cx.listener(|this, _, _, cx| this.add_ssh_connection(cx))),
                    ),
            );
        self.connection_sheet("connection-modal", sheet.into_any_element())
    }

    fn render_auth_dialog(&self, cx: &mut Context<Self>) -> AnyElement {
        let mut sheet = div()
            .flex()
            .flex_col()
            .gap(px(10.))
            .on_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| {
                if event.keystroke.key == "escape" {
                    if this.hostkey_pending.is_some() {
                        this.confirm_host_key(false, window, cx);
                    }
                    this.auth_dialog_tab = None;
                    this.clear_credentials(window, cx);
                    this.restore_terminal_key_focus(window, cx);
                    cx.notify();
                    cx.stop_propagation();
                }
            }));
        if let Some(pending) = &self.hostkey_pending {
            sheet = sheet.child("验证SSH主机公钥")
                .child(format!("{}:{} · {}", pending.config.host, pending.config.port, pending.config.user))
                .child(div().font_family(theme::MONO_FONT).text_size(px(12.)).child(pending.fingerprint.clone()))
                .child(div().text_size(px(11.)).child("尚未认证。请通过可信渠道核对指纹；信任将仅保存该连接的公开指纹。变更的已信任密钥会拒绝，不静默覆盖。"))
                .child(div().flex().gap(px(8.))
                    .child(crate::terminal_controls::action_button("hostkey-reject", "拒绝", false, cx).on_click(cx.listener(|this, _, w, cx| this.confirm_host_key(false, w, cx))))
                    .child(crate::terminal_controls::action_button("hostkey-accept", "记住指纹并连接", true, cx).on_click(cx.listener(|this, _, w, cx| this.confirm_host_key(true, w, cx)))));
        } else if let Some(id) = self.auth_dialog_tab {
            let record = self
                .sessions
                .get(&id)
                .and_then(|session| self.connections.get(&session.connection_id));
            let is_key = record.is_some_and(|r| r.auth_key);
            sheet = sheet.child("SSH认证 · 仅本次内存")
                .child(record.map(|r| format!("{}@{}:{}", r.username.as_deref().unwrap_or(""), r.host.as_deref().unwrap_or(""), r.port.unwrap_or(22))).unwrap_or_default())
                .child(field_block(if is_key { "粘贴完整私钥PEM（不读取文件）" } else { "密码" }, Input::new(&self.secret_input).id("ssh-secret-field")))
                .when(is_key, |div| div.child(field_block("私钥口令（可选）", Input::new(&self.passphrase_input).id("ssh-passphrase-field"))))
                .child(div().text_size(px(11.)).text_color(theme::muted()).child("不导入正式配置，不读keyring/私钥路径，不保存凭据。先核验主机公钥，再认证；取消或提交后清空输入框。"))
                .child(div().flex().gap(px(8.))
                    .child(crate::terminal_controls::action_button("auth-cancel", "取消", false, cx).on_click(cx.listener(|this, _, w, cx| { this.auth_dialog_tab=None; this.clear_credentials(w,cx); this.restore_terminal_key_focus(w,cx); cx.notify(); })))
                    .child(crate::terminal_controls::action_button("auth-connect", "检查指纹并连接", true, cx).on_click(cx.listener(|this, _, w, cx| this.submit_ssh_auth(w,cx)))));
        }
        self.connection_sheet("ssh-auth-modal", sheet.into_any_element())
    }

    fn render_tabs(&self, cx: &mut Context<Self>) -> AnyElement {
        let mut row = crate::shell::tab_bar_row();
        let visible: Vec<_> = self
            .workspace
            .visible_in(self.module.into())
            .into_iter()
            .cloned()
            .collect();
        let can_close = visible.len() > 1;
        let active = self.active_id();
        for tab in &visible {
            let id = tab.id;
            let is_active = active == Some(id);
            let title = tab.title();
            let mut tab_el = div()
                .id(ElementId::Name(format!("{id}").into()))
                .h(px(26.))
                .max_w(px(220.))
                .min_w_0()
                .flex_shrink_0()
                .overflow_hidden()
                .px(px(theme::SP_2))
                .rounded(px(0.))
                .flex()
                .flex_row()
                .items_center()
                .gap(px(theme::SP_1))
                .cursor_pointer()
                .hover(|d| d.bg(theme::surface_hover()))
                .bg(rgba(0x00000000))
                .border_b_2()
                .border_color(if is_active {
                    theme::accent()
                } else {
                    rgba(0x00000000)
                })
                .text_color(if is_active {
                    theme::fg()
                } else {
                    theme::muted()
                })
                .text_size(px(theme::FONT_SIZE_SM))
                .on_click(cx.listener(move |this, _, window, cx| this.select_tab(id, window, cx)))
                .on_double_click(|_, _, cx| cx.stop_propagation())
                .child(div().w(px(4.)).h(px(4.)).flex_shrink_0().rounded_full().bg(
                    if self.sessions.get(&id).is_some_and(|s| s.connected()) {
                        theme::success()
                    } else {
                        theme::meta()
                    },
                ))
                .child(div().min_w_0().truncate().child(title));
            if can_close {
                tab_el = tab_el.child(
                    div()
                        .id(ElementId::Name(format!("{id}-close").into()))
                        .px(px(4.))
                        .text_color(theme::meta())
                        .child("×")
                        .on_click(cx.listener(move |this, ev: &ClickEvent, window, cx| {
                            let _ = ev;
                            cx.stop_propagation();
                            this.close_tab(id, window, cx);
                        }))
                        .on_double_click(|_, _, cx| cx.stop_propagation()),
                );
            }
            row = row.child(tab_el);
        }
        if self.module == ModuleKind::Terminal {
            row = row.child(
                div()
                    .id("new-term-tab")
                    .h(px(28.))
                    .px(px(theme::SP_2))
                    .cursor_pointer()
                    .text_color(theme::muted())
                    .child("+")
                    .on_click(cx.listener(|this, _, window, cx| {
                        let conn = this.selected_connection.clone();
                        let conn = if this.connections.get(&conn).is_some_and(|r| {
                            matches!(
                                r.kind,
                                ConnectionKind::SshLoopback
                                    | ConnectionKind::Local
                                    | ConnectionKind::Ssh
                            )
                        }) {
                            conn
                        } else {
                            if this.fixture_port.is_some() {
                                FIXTURE_SSH_ID.to_string()
                            } else {
                                LOCAL_SHELL_ID.to_string()
                            }
                        };
                        this.open_terminal_tab(&conn, window, cx);
                    }))
                    .on_double_click(|_, _, cx| cx.stop_propagation()),
            );
        }
        row.into_any_element()
    }

    fn apply_toolbar_action(
        &mut self,
        action: crate::terminal_toolbar::ToolbarAction,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        use crate::terminal_toolbar::ToolbarAction::*;
        match action {
            MenuOpen(open) => {
                self.toolbar_menu_open = open;
                if !open {
                    self.restore_terminal_key_focus(window, cx);
                }
                cx.notify();
                return;
            }
            Interactive | External => {
                let wanted = if action == Interactive {
                    TerminalInputMode::Interactive
                } else {
                    TerminalInputMode::External
                };
                if self.term().is_some_and(|s| s.input_mode != wanted) {
                    self.toggle_input_mode(cx);
                }
            }
            ProviderSettings => {
                self.open_provider_settings(window, cx);
                return;
            }
            Settings => {
                self.open_terminal_settings(window, cx);
                return;
            }
            History => {
                self.open_history(window, cx);
                return;
            }
            Search => {
                self.open_search(window, cx);
                return;
            }
            Copy => self.copy_terminal_selection(cx),
            Paste => {
                self.paste_from_clipboard(window, cx);
                return;
            }
            CopyCwd => {
                if let Some(cwd) = self.term().and_then(|s| s.prompt.cwd.clone()) {
                    cx.write_to_clipboard(ClipboardItem::new_string(cwd));
                }
            }
            Clear => {
                if self.term().is_some_and(|s| {
                    s.connected()
                        && !s.alt_screen
                        && !s.prompt.blocks_nl_ai()
                        && s.pending.is_none()
                }) {
                    if let Some(link) = self.term().and_then(|s| s.ssh.as_ref()) {
                        let _ = link.write(b"\x0c");
                    }
                }
            }
            Bottom => {
                if let Some(s) = self.term() {
                    s.document_scroll
                        .set_offset(point(px(0.), -s.document_scroll.max_offset().y));
                }
                self.apply_scroll(
                    &TerminalScrollEvent {
                        delta: 0,
                        to_bottom: true,
                    },
                    cx,
                );
            }
            Connect => self.connect(window, cx),
            Disconnect => self.disconnect(cx),
            Mock | Unconfigured => {
                if !self
                    .sessions
                    .values()
                    .any(|s| s.pending.is_some() || s.work_status.can_stop())
                {
                    self.ai_use_mock = action == Mock;
                    if action == Unconfigured {
                        self.provider_settings.credential = None;
                    }
                }
            }
        }
        self.restore_terminal_key_focus(window, cx);
        cx.notify();
    }

    fn render_toolbar(
        &self,
        cx: &mut Context<Self>,
        showing_terminal: bool,
        connected: bool,
    ) -> AnyElement {
        let mut bar = div()
            .h(px(theme::TOOLBAR_H))
            .w_full()
            .flex_shrink_0()
            .overflow_hidden()
            .flex()
            .flex_row()
            .items_center()
            .px(px(theme::SP_2))
            .gap(px(theme::SP_2))
            .bg(theme::bg())
            .border_b_1()
            .border_color(theme::border());
        if showing_terminal {
            let sess = self.term();
            let record = sess.and_then(|s| self.connections.get(&s.connection_id));
            let local = record.is_some_and(|r| r.kind == ConnectionKind::Local);
            let state = crate::terminal_toolbar::ToolbarState {
                connected,
                connecting: sess.is_some_and(|s| s.connecting),
                transport: if self.fixture_port.is_some() {
                    "测试SSH"
                } else if local {
                    "Local"
                } else {
                    "SSH"
                },
                busy: sess.is_some_and(|s| s.alt_screen || s.prompt.blocks_nl_ai()),
                pending: sess.is_some_and(|s| s.pending.is_some()),
                model_locked: self
                    .sessions
                    .values()
                    .any(|s| s.pending.is_some() || s.work_status.can_stop()),
                mode: sess.map(|s| s.input_mode).unwrap_or_default(),
                mock: self.ai_use_mock,
                configured_model: self
                    .provider_settings
                    .credential
                    .as_ref()
                    .map(|_| self.provider_settings.applied.model.clone()),
                cwd: sess.and_then(|s| s.prompt.cwd.clone()),
                grid: if connected {
                    format!(
                        "{} · {} · {}",
                        if local {
                            omnipanel_app_core::local_pty_core::detect_shell().0
                        } else {
                            "远端shell未知".into()
                        },
                        if local {
                            std::env::consts::OS
                        } else {
                            "远端OS未知"
                        },
                        sess.map(|s| format!("{}×{}", s.term_cols, s.term_rows))
                            .unwrap_or_default()
                    )
                } else {
                    "未连接".into()
                },
                can_copy: self.terminal.read(cx).selected_text().is_some()
                    || (!self.terminal.read(cx).full_screen
                        && sess.is_some_and(|s| s.document.selection.borrow().text().is_some())),
            };
            let owner = cx.entity().downgrade();
            return crate::terminal_toolbar::toolbar(
                state,
                std::rc::Rc::new(move |action, window, cx| {
                    let _ =
                        owner.update(cx, |this, cx| this.apply_toolbar_action(action, window, cx));
                }),
            );
        } else {
            bar = bar
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .child(Input::new(&self.query_input)),
                )
                .child(
                    Button::new("run-query")
                        .compact()
                        .xsmall()
                        .text_size(px(theme::FONT_SIZE_SM))
                        .primary()
                        .label("运行")
                        .on_click(cx.listener(|this, _, window, cx| this.run_query(window, cx))),
                )
                .child(
                    Button::new("cancel-query")
                        .compact()
                        .xsmall()
                        .text_size(px(theme::FONT_SIZE_SM))
                        .label("取消查询")
                        .on_click(cx.listener(|this, _, _, cx| this.cancel_query(cx))),
                )
                .child(
                    Button::new("prev")
                        .compact()
                        .xsmall()
                        .text_size(px(theme::FONT_SIZE_SM))
                        .label("上一页")
                        .on_click(cx.listener(|this, _, window, cx| {
                            this.offset = this.offset.saturating_sub(this.limit);
                            this.reload_page(window, cx);
                        })),
                )
                .child(
                    Button::new("next")
                        .compact()
                        .xsmall()
                        .text_size(px(theme::FONT_SIZE_SM))
                        .label("下一页")
                        .on_click(cx.listener(|this, _, window, cx| {
                            let next = this.offset.saturating_add(this.limit);
                            if self_total_allows(this.total, next) {
                                this.offset = next;
                                this.reload_page(window, cx);
                            }
                        })),
                )
                .child(
                    div()
                        .text_size(px(theme::FONT_SIZE_SM))
                        .text_color(theme::muted())
                        .child(self.page_label()),
                );
            if !self.query_status.is_empty() {
                bar = bar.child(
                    div()
                        .text_size(px(theme::FONT_SIZE_SM))
                        .text_color(theme::muted())
                        .child(self.query_status.clone()),
                );
            }
            if self.query_in_flight() {
                bar = bar.child(loading_line("后台查询执行中…"));
            }
        }
        bar.into_any_element()
    }
}

fn self_total_allows(total: Option<u64>, next: u32) -> bool {
    match total {
        Some(t) => (next as u64) < t,
        None => true,
    }
}

#[cfg(test)]
#[path = "app_input_regression.rs"]
mod app_input_regression;
