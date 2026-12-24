//! Actual production NativeApp + SDK Root/Input event dispatch on GPUI TestPlatform.
//! No desktop, external host or real credentials. Provider tests explicitly
//! configure only our generated loopback protocol server with a synthetic token.

// 这些回归测试依赖 /bin/bash + OSC 133 夹具（Linux 原型遗产）；Windows 原生 UI 测试见 native/README 的 P1 计划。
#![cfg(unix)]
use super::{GuiBootstrap, NativeApp};
use gpui_kit as gpui;
use gpui_kit::{
    AppContext, Bounds, ClipboardItem, Entity, EntityInputHandler, Focusable, Modifiers,
    MouseButton, WindowBounds, WindowOptions, point, px, size,
};
use omnipanel_app_core::ai::ShellAgentPhase;
use omnipanel_app_core::{
    AppServices, ConnectionStore, NativePaths, QueryResult, ShellRunState, SshLinkEvent,
};
use omnipanel_app_core::{
    SshLink,
    local_pty_core::{ShellKind, ShellSpec, TerminalConfig},
};
use std::{sync::Arc, time::Duration};

fn runtime() -> tokio::runtime::Runtime {
    tokio::runtime::Builder::new_multi_thread()
        .worker_threads(2)
        .enable_all()
        .build()
        .unwrap()
}
fn isolated_link(
    rt: &tokio::runtime::Runtime,
    root: &std::path::Path,
    name: &str,
) -> (SshLink, Vec<u8>) {
    let home = root.join(name);
    std::fs::create_dir_all(&home).unwrap();
    let link = omnipanel_app_core::spawn_local_pty(TerminalConfig {
        working_dir: Some(home.to_string_lossy().into_owned()),
        integration_dir: Some(root.join("integration").to_string_lossy().into_owned()),
        env_vars: vec![
            ("HOME".into(), home.to_string_lossy().into_owned()),
            ("HISTFILE".into(), "/dev/null".into()),
            ("TERM".into(), "xterm-256color".into()),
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
    .unwrap();
    let initial = rt.block_on(async {
        let mut bytes = Vec::new();
        tokio::time::timeout(Duration::from_secs(3), async {
            loop {
                if let Some(SshLinkEvent::Data(data)) = link.recv().await {
                    bytes.extend(data);
                }
                if bytes.windows(7).any(|w| w == b"\x1b]133;B") {
                    break;
                }
            }
        })
        .await
        .unwrap();
        bytes
    });
    (link, initial)
}
fn open(
    cx: &mut gpui::TestAppContext,
    rt: &tokio::runtime::Runtime,
    root: &std::path::Path,
) -> (gpui::VisualTestContext, Entity<NativeApp>, SshLink) {
    let (link, initial) = isolated_link(rt, root, "shell-home");
    cx.update(gpui::init);
    let paths = NativePaths::new(root.join("native-data"));
    let services = AppServices::open_normal(paths.clone()).unwrap();
    let boot = GuiBootstrap {
        runtime: rt.handle().clone(),
        services: Arc::new(tokio::sync::Mutex::new(services)),
        fixture_addr: String::new(),
        fixture_port: None,
        tables: Vec::new(),
        first_table: String::new(),
        first_page: QueryResult {
            columns: Vec::new(),
            rows: Vec::new(),
            rows_affected: 0,
            total: Some(0),
        },
        lock: None,
        data_root: paths.root.clone(),
        connections: ConnectionStore::open_normal(&paths).unwrap(),
        ai_use_mock: false,
        fixture_db: paths.fixture_db(),
    };
    let local = link.clone();
    // gpui-kit 1.0 (gpui 0.3.0): open_window is async; tests open the window
    // synchronously through TestAppContext::open_window.
    let handle = cx.open_window(
        size(px(1100.), px(760.)),
        move |window, cx| {
            let mut app = NativeApp::new(boot, window, cx);
            app.start_local_pending = false;
            let session = app.term_mut().unwrap();
            session.ssh = Some(local);
            session.vt.advance(&initial);
            session.prompt.on_pty_bytes(
                &initial,
                &session.vt.snapshot().plain_text(),
                false,
            );
            assert_eq!(session.prompt.state, ShellRunState::Idle);
            app.push_terminal_snapshot(cx);
            app
        },
    );
    let app = handle.root(cx).expect("native window root view");
    let any_handle: gpui::AnyWindowHandle = handle.into();
    let mut window = gpui::VisualTestContext::from_window(any_handle, cx);
    draw(&mut window);
    (window, app, link)
}
fn draw(window: &mut gpui::VisualTestContext) {
    window.update(|w, cx| {
        w.draw(cx).clear(cx);
    });
}
fn click(window: &mut gpui::VisualTestContext, selector: &'static str) {
    let bounds = window
        .debug_bounds(selector)
        .unwrap_or_else(|| panic!("missing {selector}"));
    let p = point(bounds.center().x, bounds.bottom() - px(12.));
    window.simulate_mouse_down(p, MouseButton::Left, Modifiers::default());
    window.simulate_mouse_up(p, MouseButton::Left, Modifiers::default());
    draw(window);
}
fn captured(rt: &tokio::runtime::Runtime, link: &SshLink) -> String {
    rt.block_on(async {
        let mut bytes = Vec::new();
        while let Ok(Some(event)) =
            tokio::time::timeout(Duration::from_millis(60), link.recv()).await
        {
            if let SshLinkEvent::Data(data) = event {
                bytes.extend(data);
            }
        }
        String::from_utf8_lossy(&bytes).into_owned()
    })
}

#[gpui::test]
fn real_native_modal_keyboard_clipboard_tab_composition_and_cancel_never_reach_pty(
    cx: &mut gpui::TestAppContext,
) {
    let rt = runtime();
    let dir = tempfile::tempdir().unwrap();
    let (mut window, app, link) = open(cx, &rt, dir.path());
    window.update(|w, cx| {
        app.update(cx, |app, cx| {
            app.add_dialog_open = true;
            // Stale terminal focus or a late terminal paste event must fail closed.
            app.handle_terminal_input(b"must-not-reach-shell", cx);
            app.apply_paste_text("must-not-reach-shell", w, cx);
            cx.notify();
        })
    });
    draw(&mut window);
    click(&mut window, "field-名称");
    window.simulate_keystrokes("ctrl-a");
    window.simulate_input("public-test");
    draw(&mut window);
    window.update(|_, cx| assert_eq!(app.read(cx).add_name_input.read(cx).value(), "public-test"));
    window.simulate_keystrokes("tab");
    draw(&mut window);
    window.update(|w, cx| {
        assert!(
            app.read(cx)
                .add_host_input
                .read(cx)
                .focus_handle(cx)
                .is_focused(w),
            "Tab from name must focus host"
        )
    });
    window.simulate_input("127.0.0.1");
    click(&mut window, "field-端口");
    window.simulate_keystrokes("ctrl-a");
    window.simulate_input("24567");
    click(&mut window, "field-用户名");
    window
        .update(|_, cx| cx.write_to_clipboard(ClipboardItem::new_string("synthetic-user".into())));
    window.simulate_keystrokes("ctrl-v");
    draw(&mut window);
    window.update(|_, cx| {
        let app = app.read(cx);
        assert_eq!(app.add_host_input.read(cx).value(), "127.0.0.1");
        assert_eq!(app.add_port_input.read(cx).value(), "24567");
        assert_eq!(app.add_user_input.read(cx).value(), "synthetic-user");
        assert!(app.term().unwrap().typed_line.is_empty());
    });
    // Commit a marked text composition through the real InputState handler,
    // not the terminal's byte input path. This is not system IME acceptance.
    window.update(|w, cx| {
        let input = app.read(cx).add_name_input.clone();
        input.update(cx, |input, cx| {
            input.set_value("", w, cx);
            input.replace_and_mark_text_in_range(None, "ni", Some(2..2), w, cx);
            input.replace_and_mark_text_in_range(None, "你", Some(1..1), w, cx);
            input.unmark_text(w, cx);
        });
    });
    draw(&mut window);
    window.update(|_, cx| assert_eq!(app.read(cx).add_name_input.read(cx).value(), "你"));
    window.simulate_keystrokes("escape");
    draw(&mut window);
    window.update(|_, cx| assert!(!app.read(cx).add_dialog_open));
    // Saving actual edited fields persists metadata only; no new session/socket.
    window.update(|_, cx| {
        app.update(cx, |app, cx| {
            app.add_dialog_open = true;
            cx.notify();
        })
    });
    draw(&mut window);
    click(&mut window, "ssh-save");
    window.update(|w, cx| {
        app.update(cx, |app, cx| {
            assert!(!app.add_dialog_open);
            assert_eq!(app.sessions.len(), 1);
            let id = app.selected_connection.clone();
            assert_eq!(app.connections.get(&id).unwrap().port, Some(24567));
            app.open_or_focus_connection(&id, w, cx);
            app.open_or_focus_connection(&id, w, cx);
            assert_eq!(app.sessions.len(), 2);
            assert!(app.auth_dialog_tab.is_none());
            assert!(app.term().unwrap().ssh.is_none());
            assert!(app.workspace.active().unwrap().title().starts_with("SSH ·"));
        })
    });
    draw(&mut window);
    click(&mut window, "terminal-empty-connect");
    window.update(|_, cx| assert!(app.read(cx).auth_dialog_tab.is_some()));
    // Real password field receives keys/paste. Masked SDK copy/cut cannot
    // publish the secret, and cancellation clears both credential fields.
    click(&mut window, "field-密码");
    window.simulate_input("synthetic-password");
    window.update(|_, cx| {
        assert_eq!(
            app.read(cx).secret_input.read(cx).value(),
            "synthetic-password"
        )
    });
    window.update(|_, cx| {
        cx.write_to_clipboard(ClipboardItem::new_string("clipboard-sentinel".into()))
    });
    window.simulate_keystrokes("ctrl-a ctrl-c ctrl-x");
    window.update(|_, cx| {
        assert_eq!(
            cx.read_from_clipboard().and_then(|v| v.text()),
            Some("clipboard-sentinel".into())
        );
        assert_eq!(
            app.read(cx).secret_input.read(cx).value(),
            "synthetic-password"
        );
    });
    window.simulate_keystrokes("ctrl-v");
    window.update(|_, cx| {
        assert_eq!(
            app.read(cx).secret_input.read(cx).value(),
            "clipboard-sentinel"
        )
    });
    window.simulate_keystrokes("escape");
    draw(&mut window);
    window.update(|_, cx| {
        let app = app.read(cx);
        assert!(app.auth_dialog_tab.is_none());
        assert!(app.secret_input.read(cx).value().is_empty());
        assert!(app.passphrase_input.read(cx).value().is_empty());
        assert!(app.term().unwrap().typed_line.is_empty());
    });
    let data = captured(&rt, &link);
    for marker in [
        "must-not-reach-shell",
        "public-test",
        "127.0.0.1",
        "24567",
        "synthetic-user",
        "synthetic-password",
        "clipboard-sentinel",
    ] {
        assert!(!data.contains(marker), "modal text leaked to real PTY");
    }
    window.update(|_, cx| {
        assert_eq!(
            app.read(cx)
                .history
                .store
                .as_ref()
                .unwrap()
                .terminal_history_counts()
                .unwrap(),
            (0, 0)
        )
    });
    let config = std::fs::read_to_string(dir.path().join("native-data/connections.json")).unwrap();
    assert!(config.contains("24567"));
    assert!(!config.contains("synthetic-password"));
    assert!(!config.contains("clipboard-sentinel"));
    window.update(|_, cx| app.update(cx, |app, cx| app.shutdown_sessions(cx)));
}

#[gpui::test]
fn real_native_unconfigured_notice_and_local_title_both_modes_keep_busy_raw(
    cx: &mut gpui::TestAppContext,
) {
    let rt = runtime();
    let dir = tempfile::tempdir().unwrap();
    let (mut window, app, link) = open(cx, &rt, dir.path());
    window.simulate_input("请连续执行两条夹具命令");
    window.simulate_keystrokes("enter");
    draw(&mut window);
    window.update(|_, cx| {
        let app = app.read(cx);
        let session = app.term().unwrap();
        assert_eq!(session.ai_timeline.len(), 1);
        assert!(
            session.ai_timeline[0]
                .notice
                .as_deref()
                .unwrap()
                .contains("AI 未配置")
        );
        assert!(session.pending.is_none());
        assert_eq!(session.agent_phase, ShellAgentPhase::Idle);
        let title = app.workspace.active().unwrap().title();
        assert!(title.starts_with("本地终端 ·"));
        assert!(!title.contains("SSH 测试"));
    });
    let bounds = window
        .debug_bounds("terminal-ai-unconfigured-notice")
        .expect("unconfigured notice must be actually rendered");
    assert!(bounds.size.height > px(0.) && bounds.bottom() <= px(760.));
    let data = captured(&rt, &link);
    assert!(!data.contains("command not found"));
    assert!(!data.contains("]133;D;127"));
    window.update(|w, cx| {
        app.update(cx, |app, cx| {
            app.toggle_input_mode(cx);
            app.restore_terminal_key_focus(w, cx);
        })
    });
    draw(&mut window);
    window.simulate_input("请检查当前目录");
    window.simulate_keystrokes("enter");
    draw(&mut window);
    window.update(|_, cx| {
        let app = app.read(cx);
        let session = app.term().unwrap();
        assert_eq!(session.ai_timeline.len(), 2);
        assert!(
            session.ai_timeline[1]
                .notice
                .as_deref()
                .unwrap()
                .contains("未执行")
        );
        assert!(app.command_input.read(cx).value().is_empty());
    });
    // In a busy/TUI session even external-mode terminal keys remain raw.
    link.write(b"sleep 60\r").unwrap();
    let _ = captured(&rt, &link);
    window.update(|w, cx| {
        app.update(cx, |app, cx| {
            app.term_mut().unwrap().prompt.state = ShellRunState::Busy;
            app.restore_terminal_key_focus(w, cx);
        })
    });
    draw(&mut window);
    window.update(|_, cx| {
        app.update(cx, |app, cx| {
            let id = app.active_id().unwrap();
            assert!(app.start_ai(id, "请检查当前目录".into(), cx).is_none());
        })
    });
    window.simulate_keystrokes("ctrl-c");
    draw(&mut window);
    window.update(|_, cx| assert_eq!(app.read(cx).term().unwrap().ai_timeline.len(), 2));
    let data = captured(&rt, &link);
    assert!(data.contains("^C"), "busy Ctrl+C must still reach real PTY");
    window.update(|_, cx| {
        assert_eq!(
            app.read(cx)
                .history
                .store
                .as_ref()
                .unwrap()
                .terminal_history_counts()
                .unwrap(),
            (0, 0)
        )
    });
    window.update(|_, cx| app.update(cx, |app, cx| app.shutdown_sessions(cx)));
}

fn sync_pty(
    window: &mut gpui::VisualTestContext,
    app: &Entity<NativeApp>,
    rt: &tokio::runtime::Runtime,
    link: &SshLink,
) -> String {
    let bytes = captured(rt, link);
    window.update(|_, cx| {
        app.update(cx, |app, cx| {
            let s = app.term_mut().unwrap();
            s.vt.advance(bytes.as_bytes());
            let snap = s.vt.snapshot();
            s.alt_screen = snap.alt_screen;
            s.prompt
                .on_pty_bytes(bytes.as_bytes(), &snap.plain_text(), snap.alt_screen);
            // This test owns the receiver (production start_pump is deliberately not
            // started in open()); apply its completion status from actual OSC output.
            if s.prompt.state == ShellRunState::Idle && s.agent_phase == ShellAgentPhase::Executing
            {
                s.agent_phase = ShellAgentPhase::Idle;
                s.work_status = omnipanel_app_core::ai::WorkStatus::Done;
            }
            app.push_terminal_snapshot(cx);
            cx.notify();
        })
    });
    draw(window);
    bytes
}
#[gpui::test]
fn real_history_submission_keyboard_browse_draft_focus_query_navigation_and_restart(
    cx: &mut gpui::TestAppContext,
) {
    let rt = runtime();
    let dir = tempfile::tempdir().unwrap();
    let (mut window, app, link) = open(cx, &rt, dir.path());
    for n in 0..14 {
        window.simulate_input(&format!("printf 'HISTORY-{n:02}\\n'"));
        window.simulate_keystrokes("enter");
        let output = sync_pty(&mut window, &app, &rt, &link);
        assert!(output.contains(&format!("HISTORY-{n:02}")));
    }
    let id = window.update(|_, cx| {
        let app = app.read(cx);
        let s = app.term().unwrap();
        let rows = app
            .history
            .store
            .as_ref()
            .unwrap()
            .terminal_history_load_session(&s.history_session_id)
            .unwrap();
        assert_eq!(rows.len(), 14);
        assert!(rows.iter().all(|r| r.payload == "{}"));
        s.history_session_id.clone()
    });
    window.update(|w, cx| {
        app.update(cx, |a, cx| {
            a.toggle_input_mode(cx);
            a.restore_terminal_key_focus(w, cx);
        })
    });
    draw(&mut window);
    window.simulate_input("saved draft");
    window.simulate_keystrokes("up");
    window.update(|_, cx| {
        assert_eq!(
            app.read(cx).command_input.read(cx).value(),
            "printf 'HISTORY-13\\n'"
        )
    });
    window.simulate_input(" -draft-edit");
    window.update(|_, cx| {
        assert!(
            app.read(cx)
                .command_input
                .read(cx)
                .value()
                .ends_with(" -draft-edit")
        )
    });
    window.simulate_keystrokes("ctrl-a");
    window.simulate_input("saved draft");
    window.simulate_keystrokes("up");
    window.simulate_keystrokes("up down down");
    window.update(|_, cx| assert_eq!(app.read(cx).command_input.read(cx).value(), "saved draft"));
    window.simulate_keystrokes("ctrl-r");
    draw(&mut window);
    window.update(|w, cx| {
        let a = app.read(cx);
        assert!(a.history.open);
        assert!(a.history.query.read(cx).focus_handle(cx).is_focused(w));
        assert_eq!(a.history.rows.len(), 14);
    });
    // Real text editor + clipboard event dispatch; never forwarded to PTY.
    window.update(|_, cx| cx.write_to_clipboard(ClipboardItem::new_string("HSTRY13".into())));
    window.simulate_keystrokes("ctrl-v");
    draw(&mut window);
    window.update(|_, cx| {
        let a = app.read(cx);
        assert_eq!(a.history.query.read(cx).value(), "HSTRY13");
        assert_eq!(a.history.rows.len(), 1);
    });
    window.simulate_keystrokes("ctrl-a backspace");
    draw(&mut window);
    for _ in 0..12 {
        window.simulate_keystrokes("down");
    }
    draw(&mut window);
    draw(&mut window);
    window.update(|_, cx| {
        let a = app.read(cx);
        assert_eq!(a.history.selected, 12);
        assert!(
            a.history.scroll.offset().y < px(0.),
            "actual history list must scroll selected row into view"
        );
    });
    window.update(|w, cx| {
        app.update(cx, |a, cx| {
            a.handle_terminal_input(b"history-modal-leak", cx);
            a.apply_paste_text("history-paste-leak", w, cx);
        })
    });
    let no_leak = captured(&rt, &link);
    assert!(!no_leak.contains("HSTRY13"));
    assert!(!no_leak.contains("history-modal-leak"));
    assert!(!no_leak.contains("history-paste-leak"));
    window.simulate_keystrokes("enter");
    draw(&mut window);
    let draft = sync_pty(&mut window, &app, &rt, &link);
    assert!(
        !draft.contains("\x1b]133;C"),
        "choosing history must not execute"
    );
    window.update(|w, cx| {
        let a = app.read(cx);
        assert!(!a.history.open);
        assert!(a.terminal.focus_handle(cx).is_focused(w));
        assert_eq!(a.term().unwrap().typed_line, "printf 'HISTORY-01\\n'");
        assert_eq!(
            a.history
                .store
                .as_ref()
                .unwrap()
                .terminal_history_counts()
                .unwrap(),
            (1, 14)
        );
    });
    // Escape returns focus without submitting; restart a fresh real app over the same file.
    window.simulate_keystrokes("ctrl-r escape");
    draw(&mut window);
    window.update(|_, cx| app.update(cx, |a, cx| a.shutdown_sessions(cx)));
    let (mut restarted, new_app, new_link) = open(cx, &rt, dir.path());
    restarted.simulate_keystrokes("ctrl-r");
    draw(&mut restarted);
    restarted.update(|_, cx| {
        let a = new_app.read(cx);
        assert_eq!(a.history.scope, id);
        assert_eq!(a.history.rows.len(), 14);
    });
    restarted.simulate_keystrokes("escape");
    restarted.update(|_, cx| new_app.update(cx, |a, cx| a.shutdown_sessions(cx)));
    let _ = new_link;
}
#[gpui::test]
fn real_history_tab_isolation_scoped_delete_clear_unapproved_and_busy_ctrl_c(
    cx: &mut gpui::TestAppContext,
) {
    let rt = runtime();
    let dir = tempfile::tempdir().unwrap();
    let (mut window, app, link) = open(cx, &rt, dir.path());
    window.simulate_input("echo FIRST-TAB");
    window.simulate_keystrokes("enter");
    sync_pty(&mut window, &app, &rt, &link);
    let first = window.update(|_, cx| app.read(cx).active_id().unwrap());
    // Real approval write is captured; unapproved proposals and cancellation are not.
    window.update(|_, cx| {
        app.update(cx, |a, cx| {
            let p = omnipanel_app_core::ai::PendingCommand {
                session_id: format!("{first}"),
                command: "echo APPROVED-HISTORY".into(),
                summary: String::new(),
                target_label: "synthetic local".into(),
                dangerous: false,
                auto_execute: false,
                confirm_label: "execute".into(),
                second_confirm_label: None,
            };
            a.term_mut().unwrap().pending = Some(p.clone());
            assert_eq!(
                a.history
                    .store
                    .as_ref()
                    .unwrap()
                    .terminal_history_counts()
                    .unwrap()
                    .1,
                1
            );
            a.apply_approval(
                first,
                omnipanel_app_core::ai::ApprovalDecision::Cancel,
                cx,
            );
            assert_eq!(
                a.history
                    .store
                    .as_ref()
                    .unwrap()
                    .terminal_history_counts()
                    .unwrap()
                    .1,
                1
            );
            a.term_mut().unwrap().pending = Some(p);
            a.apply_approval(
                first,
                omnipanel_app_core::ai::ApprovalDecision::Approve,
                cx,
            );
        })
    });
    sync_pty(&mut window, &app, &rt, &link);
    let (second_link, second_initial) = isolated_link(&rt, dir.path(), "shell-home-second");
    let (second, second_sid) = window.update(|w, cx| {
        app.update(cx, |a, cx| {
            // TestPlatform cannot be woken by a Tokio thread. Attach a real PTY
            // just like open(); no mock success or synthetic terminal output.
            let second = a
                .workspace
                .open_terminal(omnipanel_app_core::LOCAL_SHELL_ID, "本地终端 2");
            let mut session = crate::terminal_session::TerminalSession::new(
                omnipanel_app_core::LOCAL_SHELL_ID,
                100,
                28,
            );
            session.ssh = Some(second_link.clone());
            session.vt.advance(&second_initial);
            session.prompt.on_pty_bytes(
                &second_initial,
                &session.vt.snapshot().plain_text(),
                false,
            );
            let sid = session.history_session_id.clone();
            a.sessions.insert(second, session);
            a.select_tab(second, w, cx);
            (second, sid)
        })
    });
    window.update(|_, cx| {
        assert!(
            app.read(cx)
                .history
                .store
                .as_ref()
                .unwrap()
                .terminal_history_load_session(&second_sid)
                .unwrap()
                .is_empty()
        )
    });
    window.simulate_input("echo SECOND-TAB");
    window.simulate_keystrokes("enter");
    sync_pty(&mut window, &app, &rt, &second_link);
    window.update(|w, cx| {
        app.update(cx, |a, cx| {
            a.toggle_input_mode(cx);
            a.restore_terminal_key_focus(w, cx);
        })
    });
    draw(&mut window);
    window.simulate_input("SECOND-DRAFT");
    window.simulate_keystrokes("up");
    window.update(|_, cx| {
        assert_eq!(
            app.read(cx).command_input.read(cx).value(),
            "echo SECOND-TAB"
        )
    });
    window.simulate_keystrokes("down");
    window.update(|_, cx| assert_eq!(app.read(cx).command_input.read(cx).value(), "SECOND-DRAFT"));
    window.update(|w, cx| {
        app.update(cx, |a, cx| {
            assert_ne!(a.sessions[&first].history_session_id, second_sid);
            assert_eq!(
                a.history
                    .store
                    .as_ref()
                    .unwrap()
                    .terminal_history_load_session(&second_sid)
                    .unwrap()
                    .len(),
                1
            );
            a.close_tab(second, w, cx);
            a.select_tab(first, w, cx);
            a.open_history(w, cx);
            assert!(a.history.open, "history failed to open: {}", a.status);
        })
    });
    draw(&mut window);
    click(&mut window, "history-delete");
    window.update(|_, cx| assert_eq!(app.read(cx).history.rows.len(), 1));
    click(&mut window, "history-clear-session");
    window.update(|_, cx| assert_eq!(app.read(cx).history.rows.len(), 1));
    click(&mut window, "history-clear-session");
    window.update(|_, cx| {
        let a = app.read(cx);
        assert_eq!(a.history.rows.len(), 0);
        assert_eq!(
            a.history
                .store
                .as_ref()
                .unwrap()
                .terminal_history_load_session(&second_sid)
                .unwrap()
                .len(),
            1
        );
    });
    window.simulate_keystrokes("escape");
    window.simulate_input("sleep 60");
    window.simulate_keystrokes("enter");
    sync_pty(&mut window, &app, &rt, &link);
    window.simulate_keystrokes("ctrl-r ctrl-c");
    draw(&mut window);
    window.update(|_, cx| assert!(!app.read(cx).history.open));
    let interrupted = sync_pty(&mut window, &app, &rt, &link);
    assert!(interrupted.contains("^C"));
    window.update(|_, cx| app.update(cx, |a, cx| a.shutdown_sessions(cx)));
}

#[gpui::test]
fn real_feed_search_counts_jumps_scrolls_restores_focus_and_never_writes_pty(
    cx: &mut gpui::TestAppContext,
) {
    let rt = runtime();
    let dir = tempfile::tempdir().unwrap();
    let (mut window, app, link) = open(cx, &rt, dir.path());
    window.simulate_input("printf 'SEARCH-''ALPHA\\n'");
    window.simulate_keystrokes("enter");
    sync_pty(&mut window, &app, &rt, &link);
    for n in 0..24 {
        window.simulate_input(&format!("printf 'PAD-{n:02}\\n'"));
        window.simulate_keystrokes("enter");
        let _ = sync_pty(&mut window, &app, &rt, &link);
    }
    window.simulate_input("printf 'SEARCH-BETA\\nSEARCH-''ALPHA\\n'");
    window.simulate_keystrokes("enter");
    sync_pty(&mut window, &app, &rt, &link);
    window.update(|w, cx| app.update(cx, |a, cx| a.restore_terminal_key_focus(w, cx)));
    window.simulate_keystrokes("ctrl-f");
    draw(&mut window);
    window.update(|w, cx| {
        let a = app.read(cx);
        assert!(
            a.search.open,
            "Ctrl+F must open document search, not history: {}",
            a.status
        );
        assert!(!a.history.open);
        assert!(a.search.query.read(cx).focus_handle(cx).is_focused(w));
    });
    window.update(|_, cx| cx.write_to_clipboard(ClipboardItem::new_string("SEARCH-ALPHA".into())));
    window.simulate_keystrokes("ctrl-v");
    draw(&mut window);
    draw(&mut window);
    window.update(|_, cx| {
        let a = app.read(cx);
        assert_eq!(a.search.query.read(cx).value(), "SEARCH-ALPHA");
        assert_eq!(
            a.search.matches.len(),
            2,
            "visible occurrence count (output only; typed command splits the needle)"
        );
        assert_eq!(a.search.focus_index, 0);
        assert!(a.search.current_id.is_some());
        assert!(a.search.matches[0].start < a.search.matches[1].start);
    });
    let leaked = captured(&rt, &link);
    assert!(
        !leaked.contains("SEARCH-ALPHA: command not found")
            && !leaked.contains("command not found"),
        "search query must not reach PTY"
    );
    // Ctrl+F again after layout so the first-hit scroll uses registered canvas bounds.
    window.simulate_keystrokes("ctrl-f");
    draw(&mut window);
    draw(&mut window);
    window.update(|_, cx| {
        let a = app.read(cx);
        assert!(a.search.open);
        assert_eq!(a.search.focus_index, 0);
    });
    let first = window.update(|_, cx| app.read(cx).term().unwrap().document_scroll.offset().y);
    window.simulate_keystrokes("enter");
    draw(&mut window);
    draw(&mut window);
    window.update(|_,cx| {
        let a=app.read(cx);
        assert_eq!(a.search.focus_index, 1);
        let y=a.term().unwrap().document_scroll.offset().y;
        assert!(y < first, "next occurrence in the tall live document must actually scroll, first={first:?} next={y:?}");
    });
    window.simulate_keystrokes("shift-enter");
    draw(&mut window);
    window.update(|_, cx| assert_eq!(app.read(cx).search.focus_index, 0));
    click(&mut window, "feed-search-kind-ai");
    window.update(|_, cx| {
        assert!(
            app.read(cx).search.matches.is_empty(),
            "kind=AI must not count shell text"
        )
    });
    click(&mut window, "feed-search-kind-all");
    window.simulate_keystrokes("escape");
    draw(&mut window);
    window.update(|w, cx| {
        let a = app.read(cx);
        assert!(!a.search.open);
        assert!(a.terminal.focus_handle(cx).is_focused(w));
        assert!(
            a.term().unwrap().typed_line.is_empty()
                || !a.term().unwrap().typed_line.contains("SEARCH-ALPHA")
        );
    });
    window.simulate_keystrokes("ctrl-r");
    draw(&mut window);
    window.update(|_, cx| {
        let a = app.read(cx);
        assert!(a.history.open);
        assert!(!a.search.open);
    });
    window.simulate_keystrokes("escape");
    draw(&mut window);
    window.simulate_keystrokes("ctrl-f");
    draw(&mut window);
    window.update(|_, cx| {
        let a = app.read(cx);
        assert!(a.search.open);
        assert!(!a.history.open);
    });
    window.simulate_keystrokes("escape");
    window.simulate_input("请查找这段中文说明");
    window.simulate_keystrokes("enter");
    draw(&mut window);
    window.simulate_keystrokes("ctrl-f");
    draw(&mut window);
    window.simulate_keystrokes("ctrl-a");
    window.simulate_input("未配置");
    draw(&mut window);
    click(&mut window, "feed-search-kind-ai");
    draw(&mut window);
    window.update(|_, cx| {
        let a = app.read(cx);
        assert!(a.search.matches.len() >= 1);
        assert!(
            a.search
                .matches
                .iter()
                .any(|m| m.unit_id.starts_with("ai-"))
        );
    });
    window.simulate_keystrokes("escape");
    window.simulate_input("sleep 60");
    window.simulate_keystrokes("enter");
    sync_pty(&mut window, &app, &rt, &link);
    window.update(|_, cx| {
        app.update(cx, |a, _cx| {
            a.term_mut().unwrap().prompt.state = omnipanel_app_core::ShellRunState::Busy;
            a.term_mut().unwrap().alt_screen = false;
        })
    });
    // blocks_nl_ai is derived from state; mark busy so document search stays closed.
    window.update(|w, cx| {
        app.update(cx, |a, cx| {
            a.term_mut().unwrap().prompt.state = omnipanel_app_core::ShellRunState::Busy;
            a.restore_terminal_key_focus(w, cx);
        })
    });
    window.simulate_keystrokes("ctrl-f");
    draw(&mut window);
    window.update(|_, cx| {
        assert!(
            !app.read(cx).search.open,
            "busy Ctrl+F must remain raw and not open search"
        )
    });
    window.simulate_keystrokes("ctrl-c");
    let data = sync_pty(&mut window, &app, &rt, &link);
    assert!(data.contains("^C"), "busy Ctrl+C must still reach real PTY");
    window.update(|_, cx| app.update(cx, |a, cx| a.shutdown_sessions(cx)));
}

#[gpui::test]
fn session_header_plus_real_hit_opens_configuration(cx: &mut gpui::TestAppContext) {
    let rt = runtime();
    let dir = tempfile::tempdir().unwrap();
    let (mut window, app, _link) = open(cx, &rt, dir.path());
    let bounds = window.debug_bounds("open-add-connection").unwrap();
    let p = bounds.center();
    window.simulate_mouse_down(p, MouseButton::Left, Modifiers::default());
    window.simulate_mouse_up(p, MouseButton::Left, Modifiers::default());
    draw(&mut window);
    window.update(|w, cx| {
        let a = app.read(cx);
        assert!(
            a.add_dialog_open,
            "actual header plus hit must open configuration; bounds={bounds:?}"
        );
        assert!(a.add_name_input.read(cx).focus_handle(cx).is_focused(w));
    });
    window.update(|_, cx| app.update(cx, |a, cx| a.shutdown_sessions(cx)));
}

#[gpui::test]
fn visible_ssh_entry_real_click_edit_save_sidebar_connect_and_shortcut(
    cx: &mut gpui::TestAppContext,
) {
    let rt = runtime();
    let dir = tempfile::tempdir().unwrap();
    let (mut window, app, link) = open(cx, &rt, dir.path());
    let entry = window
        .debug_bounds("new-ssh-visible")
        .expect("visible text button");
    assert!(
        entry.top() >= px(30.) && entry.size.height >= px(28.),
        "entry must be outside CSD and usable: {entry:?}"
    );
    click(&mut window, "new-ssh-visible");
    window.update(|w, cx| {
        let a = app.read(cx);
        assert!(a.add_dialog_open);
        assert!(a.add_name_input.read(cx).focus_handle(cx).is_focused(w));
    });
    for (field, value) in [
        ("field-名称", "public-click-target"),
        ("field-主机", "127.0.0.1"),
        ("field-端口", "24568"),
        ("field-用户名", "synthetic-user"),
    ] {
        click(&mut window, field);
        window.simulate_keystrokes("ctrl-a");
        window.simulate_input(value);
    }
    click(&mut window, "ssh-save");
    let selector = window.update(|_, cx| {
        let a = app.read(cx);
        assert!(!a.add_dialog_open);
        assert_eq!(
            a.sessions.len(),
            1,
            "save must not connect or open a session"
        );
        assert!(a.auth_dialog_tab.is_none());
        format!("session-saved-{}", a.selected_connection)
    });
    // Real hit dispatch on saved sidebar row, not open_or_focus_connection().
    let b = window
        .debug_bounds(Box::leak(selector.into_boxed_str()))
        .unwrap();
    for _ in 0..2 {
        window.simulate_mouse_down(b.center(), MouseButton::Left, Modifiers::default());
        window.simulate_mouse_up(b.center(), MouseButton::Left, Modifiers::default());
        draw(&mut window);
    }
    window.update(|_, cx| {
        let a = app.read(cx);
        assert_eq!(a.sessions.len(), 2);
        assert!(!a.term().unwrap().connected());
        assert!(!a.term().unwrap().connecting);
        assert!(a.auth_dialog_tab.is_none());
    });
    click(&mut window, "terminal-empty-connect");
    window.update(|w, cx| {
        let a = app.read(cx);
        assert!(a.auth_dialog_tab.is_some());
        assert!(a.secret_input.read(cx).focus_handle(cx).is_focused(w));
    });
    window.simulate_input("synthetic-no-network");
    window.simulate_keystrokes("escape");
    draw(&mut window);
    window.update(|_, cx| {
        let a = app.read(cx);
        assert!(a.auth_dialog_tab.is_none());
        assert!(a.secret_input.read(cx).value().is_empty());
    });
    window.simulate_keystrokes("ctrl-shift-n");
    draw(&mut window);
    window.update(|w, cx| {
        let a = app.read(cx);
        assert!(a.add_dialog_open);
        assert!(a.add_name_input.read(cx).focus_handle(cx).is_focused(w));
    });
    window.simulate_keystrokes("escape");
    draw(&mut window);
    assert!(!captured(&rt, &link).contains("synthetic-no-network"));
    window.update(|_, cx| app.update(cx, |a, cx| a.shutdown_sessions(cx)));
}

#[gpui::test]
fn actual_connection_completion_reconciles_stty_resize_close_reconnect(
    cx: &mut gpui::TestAppContext,
) {
    let rt = runtime();
    let dir = tempfile::tempdir().unwrap();
    let (mut window, app, link) = open(cx, &rt, dir.path());
    // Reproduce connect-in-flight: transport was spawned 100x28, layout already
    // recorded latest dimensions, and the same-size early return would skip it.
    link.resize(100, 28).unwrap();
    window.update(|_, cx| {
        app.update(cx, |a, cx| {
            let id = a.active_id().unwrap();
            a.term_mut().unwrap().ssh = None;
            a.apply_resize(93, 25, cx);
            a.install_connected_link(id, link.clone()).unwrap();
        })
    });
    link.write(b"\rstty size\r").unwrap();
    let text = sync_pty(&mut window, &app, &rt, &link);
    assert!(
        text.contains("25 93\r\n"),
        "initial real bash stty must agree with layout 93x25, got {text:?}"
    );
    // A second size update must really reach the kernel PTY, not only toolbar.
    window.update(|_, cx| app.update(cx, |a, cx| a.apply_resize(71, 19, cx)));
    link.write(b"stty size\r").unwrap();
    let text = sync_pty(&mut window, &app, &rt, &link);
    assert!(text.contains("19 71\r\n"), "real resize, got {text:?}");
    window.update(|_, cx| app.update(cx, |a, cx| a.disconnect(cx)));
    assert!(
        link.write(b"must-not-run\r").is_err(),
        "closed transport must reject writes"
    );
    let (second, initial) = isolated_link(&rt, dir.path(), "reconnect-home");
    window.update(|_, cx| {
        app.update(cx, |a, _cx| {
            let id = a.active_id().unwrap();
            a.term_mut().unwrap().submitted_history_id = Some("previous-transport-row".into());
            a.term_mut().unwrap().renew_generation();
            assert!(a.term().unwrap().submitted_history_id.is_none(), "reconnect must not complete an old transport row");
            a.install_connected_link(id, second.clone()).unwrap();
            let s = a.term_mut().unwrap();
            s.vt.advance(&initial);
        })
    });
    second.write(b"stty size\r").unwrap();
    let text = sync_pty(&mut window, &app, &rt, &second);
    let (cols, rows) = window.update(|_, cx| {
        let a = app.read(cx);
        (a.term().unwrap().term_cols, a.term().unwrap().term_rows)
    });
    // draw/layout may update dimensions again; compare against actual stored layout.
    assert!(
        text.contains(&format!("{rows} {cols}\r\n")),
        "reconnect must reconcile latest dimensions {cols}x{rows}: {text:?}"
    );
    window.update(|_, cx| app.update(cx, |a, cx| a.shutdown_sessions(cx)));
}

fn external_mode(window: &mut gpui::VisualTestContext, app: &Entity<NativeApp>) {
    window.update(|w, cx| {
        app.update(cx, |a, cx| {
            if a.term().unwrap().input_mode
                != omnipanel_app_core::ai::TerminalInputMode::External
            {
                a.toggle_input_mode(cx);
            }
            a.restore_terminal_key_focus(w, cx);
        })
    });
    draw(window);
}
fn type_commandbar(window: &mut gpui::VisualTestContext, command: &str) {
    click(window, "commandbar-field");
    window.simulate_keystrokes("ctrl-a");
    window.simulate_input(command);
    draw(window);
}
#[gpui::test]
fn commandbar_real_field_enter_button_stdout_exit_history_and_nl_no_shell(
    cx: &mut gpui::TestAppContext,
) {
    let rt = runtime();
    let dir = tempfile::tempdir().unwrap();
    let (mut window, app, link) = open(cx, &rt, dir.path());
    external_mode(&mut window, &app);
    let cmd = r#"printf '%s\n' '命令栏甲🙂'"#;
    click(&mut window, "commandbar-field");
    window.update(|_, cx| cx.write_to_clipboard(ClipboardItem::new_string(cmd.into())));
    window.simulate_keystrokes("ctrl-v");
    draw(&mut window);
    assert!(
        !captured(&rt, &link).contains("命令栏甲"),
        "paste cannot execute or type into PTY"
    );
    window.update(|_, cx| {
        let a = app.read(cx);
        assert_eq!(a.command_input.read(cx).value(), cmd);
        assert_eq!(
            a.history
                .store
                .as_ref()
                .unwrap()
                .terminal_history_counts()
                .unwrap()
                .1,
            0
        );
    });
    window.simulate_keystrokes("enter");
    let out = sync_pty(&mut window, &app, &rt, &link);
    assert!(out.contains("命令栏甲🙂\r\n"), "actual UTF8 stdout {out:?}");
    window.update(|_, cx| {
        let a = app.read(cx);
        assert_eq!(a.term().unwrap().prompt.last_exit_code, Some(0));
        assert!(a.command_input.read(cx).value().is_empty());
        assert!(a.term().unwrap().ai_timeline.is_empty());
        let rows = a
            .history
            .store
            .as_ref()
            .unwrap()
            .terminal_history_load_session(&a.term().unwrap().history_session_id)
            .unwrap();
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].command, cmd);
    });
    type_commandbar(&mut window, r#"printf '%s\n' '真实退出'; false"#);
    click(&mut window, "commandbar-submit");
    let out = sync_pty(&mut window, &app, &rt, &link);
    assert!(out.contains("真实退出\r\n"));
    window.update(|_, cx| assert_eq!(app.read(cx).term().unwrap().prompt.last_exit_code, Some(1)));
    for query in [
        "帮我看看当前输出",
        "# printf SHOULD-NOT-SHELL",
        "/agent explain output",
    ] {
        type_commandbar(&mut window, query);
        window.simulate_keystrokes("enter");
        draw(&mut window);
        assert!(!captured(&rt, &link).contains("SHOULD-NOT-SHELL"));
        window.update(|_, cx| {
            let a = app.read(cx);
            assert!(
                a.term()
                    .unwrap()
                    .ai_timeline
                    .last()
                    .unwrap()
                    .notice
                    .as_ref()
                    .unwrap()
                    .contains("未发送给模型")
            );
            assert_eq!(
                a.history
                    .store
                    .as_ref()
                    .unwrap()
                    .terminal_history_counts()
                    .unwrap()
                    .1,
                2
            );
        });
    }
    // Unknown and alt-screen reject field Enter, do not clear retained draft.
    for alt in [false, true] {
        type_commandbar(&mut window, "printf NEVER-UNKNOWN");
        window.update(|_, cx| {
            app.update(cx, |a, _cx| {
                let s = a.term_mut().unwrap();
                s.alt_screen = alt;
                s.prompt.state = omnipanel_app_core::ShellRunState::Unknown;
            })
        });
        window.simulate_keystrokes("enter");
        assert!(!captured(&rt, &link).contains("NEVER-UNKNOWN"));
        window.update(|_, cx| {
            app.update(cx, |a, cx| {
                assert_eq!(a.command_input.read(cx).value(), "printf NEVER-UNKNOWN");
                let s = a.term_mut().unwrap();
                s.alt_screen = false;
                s.prompt.state = omnipanel_app_core::ShellRunState::Idle;
                cx.notify();
            })
        });
        draw(&mut window);
    }
    type_commandbar(&mut window, "sleep 30");
    window.simulate_keystrokes("enter");
    sync_pty(&mut window, &app, &rt, &link);
    draw(&mut window);
    window.simulate_keystrokes("ctrl-c");
    let out = sync_pty(&mut window, &app, &rt, &link);
    assert!(out.contains("^C"));
    window.update(|_, cx| {
        let a = app.read(cx);
        assert_eq!(a.term().unwrap().prompt.last_exit_code, Some(130));
        assert_eq!(
            a.history
                .store
                .as_ref()
                .unwrap()
                .terminal_history_counts()
                .unwrap()
                .1,
            3
        );
    });
    window.update(|_, cx| app.update(cx, |a, cx| a.shutdown_sessions(cx)));
}

#[gpui::test]
fn commandbar_pending_blocks_field_submit_and_cancel_never_executes(cx: &mut gpui::TestAppContext) {
    let rt = runtime();
    let dir = tempfile::tempdir().unwrap();
    let (mut window, app, link) = open(cx, &rt, dir.path());
    external_mode(&mut window, &app);
    window.update(|_, cx| {
        app.update(cx, |a, cx| {
            let id = a.active_id().unwrap();
            let s = a.term_mut().unwrap();
            let mut turn = omnipanel_app_core::AiTimelineTurn::start("synthetic approval test");
            turn.on_proposed("printf CANCELLED-NOT-RUN");
            s.document
                .begin_ai(&s.vt.document_snapshot(), s.ai_timeline.len());
            s.ai_timeline.push(turn);
            s.pending = Some(omnipanel_app_core::ai::PendingCommand {
                session_id: format!("{id}"),
                command: "printf CANCELLED-NOT-RUN".into(),
                summary: String::new(),
                target_label: "synthetic local".into(),
                dangerous: false,
                auto_execute: false,
                confirm_label: "执行".into(),
                second_confirm_label: None,
            });
            s.approval_slot = Some(omnipanel_app_core::ai::ApprovalSlot::new());
            s.agent_phase = ShellAgentPhase::AwaitingApproval;
            cx.notify();
        })
    });
    draw(&mut window);
    type_commandbar(&mut window, "printf BYPASS-NOT-RUN");
    window.simulate_keystrokes("tab");
    window.update(|_, cx| {
        assert!(
            !app.read(cx).completion.open,
            "pending approval disables completion"
        )
    });
    click(&mut window, "commandbar-field");
    window.simulate_keystrokes("enter");
    draw(&mut window);
    assert!(!captured(&rt, &link).contains("NOT-RUN"));
    window.update(|_, cx| {
        let a = app.read(cx);
        assert!(a.term().unwrap().pending.is_some());
        assert_eq!(a.command_input.read(cx).value(), "printf BYPASS-NOT-RUN");
        assert_eq!(
            a.history
                .store
                .as_ref()
                .unwrap()
                .terminal_history_counts()
                .unwrap()
                .1,
            0
        );
    });
    click(&mut window, "ai-cancel");
    assert!(!captured(&rt, &link).contains("NOT-RUN"));
    window.update(|_, cx| {
        let a = app.read(cx);
        assert!(a.term().unwrap().pending.is_none());
        assert_eq!(
            a.history
                .store
                .as_ref()
                .unwrap()
                .terminal_history_counts()
                .unwrap()
                .1,
            0
        );
    });
    type_commandbar(&mut window, "printf SAFE-AFTER-CANCEL");
    click(&mut window, "commandbar-submit");
    let out = sync_pty(&mut window, &app, &rt, &link);
    assert!(out.contains("SAFE-AFTER-CANCEL"));
    assert!(!out.contains("CANCELLED-NOT-RUN"));
    window.update(|_, cx| app.update(cx, |a, cx| a.shutdown_sessions(cx)));
}

#[gpui::test]
fn commandbar_current_local_and_generated_ssh_tabs_exact_utf8_no_cross_write(
    cx: &mut gpui::TestAppContext,
) {
    let rt = runtime();
    let dir = tempfile::tempdir().unwrap();
    let (mut window, app, local) = open(cx, &rt, dir.path());
    external_mode(&mut window, &app);
    let first = window.update(|_, cx| app.read(cx).active_id().unwrap());
    type_commandbar(&mut window, r#"printf '%s\n' '本地甲🙂'"#);
    window.simulate_keystrokes("enter");
    let out = sync_pty(&mut window, &app, &rt, &local);
    assert!(out.contains("本地甲🙂\r\n"));
    let server = rt
        .block_on(omnipanel_app_core::start_local_ssh_fixture())
        .unwrap();
    let pin = rt
        .block_on(omnipanel_app_core::session_transport::probe_key(
            server.host.clone(),
            server.port,
            omnipanel_app_core::CancelToken::new(),
        ))
        .unwrap();
    let config = omnipanel_app_core::SshConfig {
        host: server.host.clone(),
        port: server.port,
        user: server.user.clone(),
        auth: omnipanel_app_core::SshAuth::Password {
            password: server.password.clone(),
        },
        public_ip: None,
    };
    let ssh = rt
        .block_on(omnipanel_app_core::connect_verified_ssh(
            config, 100, 28, pin,
        ))
        .unwrap();
    let initial = rt.block_on(async {
        let mut out = Vec::new();
        tokio::time::timeout(Duration::from_secs(4), async {
            loop {
                if let Some(SshLinkEvent::Data(b)) = ssh.recv().await {
                    out.extend(b);
                }
                if out.windows(7).any(|x| x == b"\x1b]133;B") {
                    break;
                }
            }
        })
        .await
        .unwrap();
        out
    });
    let second = window.update(|w, cx| {
        app.update(cx, |a, cx| {
            let id = a
                .workspace
                .open_terminal("synthetic-ssh-commandbar", "SSH 合成命令栏");
            let mut s =
                crate::terminal_session::TerminalSession::new("synthetic-ssh-commandbar", 100, 28);
            s.ssh = Some(ssh.clone());
            s.vt.advance(&initial);
            s.prompt
                .on_pty_bytes(&initial, &s.vt.snapshot().plain_text(), false);
            assert_eq!(s.prompt.state, ShellRunState::Idle);
            s.input_mode = omnipanel_app_core::ai::TerminalInputMode::External;
            a.sessions.insert(id, s);
            a.select_tab(id, w, cx);
            id
        })
    });
    draw(&mut window);
    external_mode(&mut window, &app);
    window.update(|_, cx| {
        app.update(cx, |a, _| {
            a.completion.scope = Some(dir.path().to_path_buf())
        })
    });
    // Selecting the new tab resizes its genuine SSH PTY; settle that prompt
    // redraw BEFORE measuring completion-only I/O. Resize is not a write().
    let _remote_resize_redraw = captured(&rt, &ssh);
    let _local_resize_redraw = captured(&rt, &local);
    type_commandbar(&mut window, "cat ");
    window.simulate_keystrokes("tab");
    draw(&mut window);
    window.update(|_, cx| {
        let a = app.read(cx);
        assert!(a.completion.open);
        assert!(a.completion.rows.is_empty());
        assert!(a.completion.message.contains("SFTP unsupported"));
    });
    window.simulate_keystrokes("enter");
    assert!(captured(&rt, &ssh).is_empty());
    assert!(captured(&rt, &local).is_empty());
    assert_eq!(ssh.write_attempt_count(), 0);
    window.simulate_keystrokes("escape");
    type_commandbar(&mut window, r#"printf '%s\n' '远端乙🙂'; false"#);
    click(&mut window, "commandbar-submit");
    let out = sync_pty(&mut window, &app, &rt, &ssh);
    assert!(out.contains("远端乙🙂\r\n"), "actual remote output {out:?}");
    assert!(!captured(&rt, &local).contains("远端乙"));
    window.update(|w, cx| {
        app.update(cx, |a, cx| {
            let s = &a.sessions[&second];
            assert_eq!(s.prompt.last_exit_code, Some(1));
            let rows = a
                .history
                .store
                .as_ref()
                .unwrap()
                .terminal_history_load_session(&s.history_session_id)
                .unwrap();
            assert_eq!(rows.len(), 1);
            assert!(rows[0].command.contains("远端乙🙂"));
            assert_eq!(a.sessions[&first].prompt.last_exit_code, Some(0));
            a.select_tab(first, w, cx);
        })
    });
    draw(&mut window);
    external_mode(&mut window, &app);
    type_commandbar(&mut window, r#"printf '%s\n' '本地丙🙂'"#);
    window.simulate_keystrokes("enter");
    let out = sync_pty(&mut window, &app, &rt, &local);
    assert!(out.contains("本地丙🙂\r\n"));
    assert!(!captured(&rt, &ssh).contains("本地丙"));
    window.update(|_, cx| {
        app.update(cx, |a, cx| {
            assert!(a.fixture_port.is_none(), "normal app emits no test audit");
            a.shutdown_sessions(cx)
        })
    });
    rt.block_on(ssh.disconnect());
    let _guard = rt.enter();
    server.shutdown();
}

fn finish_completion(window: &mut gpui::VisualTestContext) {
    window.run_until_parked();
    let executor = window.update(|_, cx| cx.background_executor().clone());
    executor.advance_clock(Duration::from_millis(90));
    window.run_until_parked();
    draw(window);
}
#[gpui::test]
fn completion_real_field_saved_history_paths_navigation_accept_never_executes(
    cx: &mut gpui::TestAppContext,
) {
    let rt = runtime();
    let dir = tempfile::tempdir().unwrap();
    let home = dir.path().join("shell-home");
    std::fs::create_dir_all(home.join("folder")).unwrap();
    for name in ["space 中文.txt", "中文.txt", ".hidden"] {
        std::fs::write(home.join(name), "public completion content\n").unwrap();
    }
    std::fs::write(home.join("folder/inside.txt"), "public inside\n").unwrap();
    let (mut window, app, link) = open(cx, &rt, dir.path());
    external_mode(&mut window, &app);
    window.update(|_, cx| {
        app.update(cx, |a, _| {
            a.completion.scope = Some(dir.path().to_path_buf());
            assert_eq!(a.term().unwrap().prompt.cwd.as_deref(), home.to_str());
        })
    });
    for command in [
        "printf 'COMPLETION-HISTORY-A\\n'",
        "printf 'COMPLETION-HISTORY-B\\n'",
        "printf 'COMPLETION-HISTORY-A\\n'",
    ] {
        type_commandbar(&mut window, command);
        window.simulate_keystrokes("enter");
        assert!(sync_pty(&mut window, &app, &rt, &link).contains("COMPLETION-HISTORY"));
    }
    let count = window.update(|_, cx| {
        app.read(cx)
            .history
            .store
            .as_ref()
            .unwrap()
            .terminal_history_counts()
            .unwrap()
            .1
    });
    let writes = link.write_attempt_count();
    assert_eq!(writes, 3);
    type_commandbar(&mut window, "printf");
    window.simulate_keystrokes("tab");
    draw(&mut window);
    assert!(window.debug_bounds("command-completion").is_some());
    assert!(window.debug_bounds("completion-row-1").is_some());
    let initial = window.update(|_, cx| {
        let a = app.read(cx);
        assert_eq!(a.completion.rows.len(), 2, "saved history dedup");
        assert!(a.completion.rows.iter().all(|r| r.source == "history"));
        a.completion.rows[0].insert.clone()
    });
    window.simulate_keystrokes("down");
    window.update(|_, cx| assert_eq!(app.read(cx).completion.selected, 1));
    window.simulate_keystrokes("up");
    window.simulate_keystrokes("enter");
    draw(&mut window);
    window.update(|w, cx| {
        let a = app.read(cx);
        assert!(!a.completion.open);
        assert_eq!(a.command_input.read(cx).value(), initial);
        assert_eq!(a.term().unwrap().command_draft, initial);
        assert!(a.command_input.read(cx).focus_handle(cx).is_focused(w));
    });
    assert!(
        captured(&rt, &link).is_empty(),
        "accept history cannot write PTY/stdout"
    );
    assert_eq!(
        link.write_attempt_count(),
        writes,
        "history acceptance/arrows cannot even attempt a PTY write"
    );
    // A held Enter repeat from the selection key must not become a submission.
    window.simulate_event(gpui::KeyDownEvent {
        keystroke: gpui::Keystroke::parse("enter").unwrap(),
        is_held: true,
        prefer_character_input: false,
    });
    assert!(
        captured(&rt, &link).is_empty(),
        "held Enter cannot execute the accepted draft"
    );
    window.simulate_event(gpui::KeyUpEvent {
        keystroke: gpui::Keystroke::parse("enter").unwrap(),
    });
    window.update(|_, cx| assert!(!app.read(cx).completion.enter_latch));

    type_commandbar(&mut window, "cat ");
    window.simulate_keystrokes("tab");
    finish_completion(&mut window);
    assert!(window.debug_bounds("completion-row-2").is_some());
    window.simulate_input("s");
    window.simulate_input("p");
    finish_completion(&mut window);
    window.update(|_, cx| {
        assert_eq!(
            app.read(cx)
                .completion
                .rows
                .iter()
                .map(|r| r.label.as_str())
                .collect::<Vec<_>>(),
            vec!["space 中文.txt"]
        )
    });
    window.simulate_keystrokes("ctrl-a");
    window.simulate_input("cat ");
    finish_completion(&mut window);

    window.update(|_, cx| {
        let a = app.read(cx);
        assert_eq!(
            a.completion
                .rows
                .iter()
                .map(|r| r.label.as_str())
                .collect::<Vec<_>>(),
            vec!["space 中文.txt", "中文.txt", "folder/"]
        );
    });
    window.simulate_keystrokes("down");
    window.simulate_keystrokes("shift-tab");
    window.simulate_keystrokes("tab");
    draw(&mut window);
    window.update(|_, cx| {
        let a = app.read(cx);
        assert_eq!(a.command_input.read(cx).value(), "cat 'space 中文.txt'");
        assert_eq!(
            a.command_input.read(cx).cursor(),
            "cat 'space 中文.txt'".len()
        );
        assert!(!a.completion.open);
    });
    // Re-open quoted filename and accept Enter: still no execution.
    window.simulate_keystrokes("tab");
    finish_completion(&mut window);
    window.simulate_keystrokes("enter");
    assert!(captured(&rt, &link).is_empty());
    type_commandbar(&mut window, "cat no-matching-public-98765");
    window.simulate_keystrokes("tab");
    finish_completion(&mut window);
    window.simulate_keystrokes("enter");
    window.simulate_keystrokes("tab");
    window.update(|_, cx| {
        let a = app.read(cx);
        assert!(a.completion.open);
        assert!(a.completion.rows.is_empty());
        assert_eq!(
            a.command_input.read(cx).value(),
            "cat no-matching-public-98765"
        );
    });
    window.simulate_keystrokes("escape");
    draw(&mut window);
    window.update(|w, cx| {
        assert!(
            app.read(cx)
                .command_input
                .read(cx)
                .focus_handle(cx)
                .is_focused(w)
        )
    });
    assert!(captured(&rt, &link).is_empty());
    window.update(|_, cx| {
        assert_eq!(
            app.read(cx)
                .history
                .store
                .as_ref()
                .unwrap()
                .terminal_history_counts()
                .unwrap()
                .1,
            count
        )
    });
    type_commandbar(&mut window, "git ");
    window.simulate_keystrokes("tab");
    draw(&mut window);
    window.simulate_keystrokes("right");
    draw(&mut window);
    assert!(window.debug_bounds("completion-row-8").is_some());
    window.simulate_keystrokes("left");
    draw(&mut window);
    click(&mut window, "completion-row-0");
    window.update(|_, cx| assert_eq!(app.read(cx).command_input.read(cx).value(), "git status"));
    assert!(
        captured(&rt, &link).is_empty(),
        "mouse selection of official static template is not execution"
    );
    assert_eq!(
        link.write_attempt_count(),
        writes,
        "all path/template acceptance and empty Enter are draft-only"
    );
    type_commandbar(&mut window, "cd folder");
    window.simulate_keystrokes("enter");
    sync_pty(&mut window, &app, &rt, &link);
    window.update(|_, cx| {
        assert_eq!(
            app.read(cx).term().unwrap().prompt.cwd.as_deref(),
            home.join("folder").to_str()
        )
    });
    type_commandbar(&mut window, "cat ");
    window.simulate_keystrokes("tab");
    finish_completion(&mut window);
    window.update(|_, cx| {
        assert_eq!(
            app.read(cx)
                .completion
                .rows
                .iter()
                .map(|r| r.label.as_str())
                .collect::<Vec<_>>(),
            vec!["inside.txt"]
        )
    });
    window.simulate_keystrokes("enter");
    assert!(captured(&rt, &link).is_empty());
    type_commandbar(&mut window, "printf");
    window.simulate_keystrokes("tab");
    window.simulate_keystrokes("ctrl-r");
    draw(&mut window);
    window.update(|_, cx| {
        let a = app.read(cx);
        assert!(a.history.open);
        assert!(!a.completion.open);
    });
    window.simulate_keystrokes("escape");
    window.simulate_keystrokes("ctrl-f");
    draw(&mut window);
    window.update(|_, cx| {
        let a = app.read(cx);
        assert!(a.search.open);
        assert!(!a.completion.open);
    });
    window.simulate_keystrokes("escape");
    let _find_resize_redraw = captured(&rt, &link);
    assert_eq!(
        link.write_attempt_count(),
        writes + 1,
        "only the explicit cd added one write"
    );
    type_commandbar(&mut window, "# explain output");
    window.simulate_keystrokes("tab");
    draw(&mut window);
    window.update(|_, cx| {
        let a = app.read(cx);
        assert!(a.completion.rows.is_empty());
        assert!(a.completion.message.contains("AI / Plan"));
    });
    window.simulate_keystrokes("enter");
    assert!(captured(&rt, &link).is_empty());
    window.simulate_keystrokes("escape");
    window.update(|_, cx| app.update(cx, |a, cx| a.shutdown_sessions(cx)));
}
#[gpui::test]
fn completion_real_two_tab_async_generation_draft_isolation(cx: &mut gpui::TestAppContext) {
    let rt = runtime();
    let dir = tempfile::tempdir().unwrap();
    let (mut window, app, first_link) = open(cx, &rt, dir.path());
    external_mode(&mut window, &app);
    let first = window.update(|_, cx| app.read(cx).active_id().unwrap());
    let _initial_resize_redraw = captured(&rt, &first_link);
    std::fs::write(
        dir.path().join("shell-home/only-first.txt"),
        "public first\n",
    )
    .unwrap();
    let (second_link, initial) = isolated_link(&rt, dir.path(), "other-home");
    std::fs::write(
        dir.path().join("other-home/only-second.txt"),
        "public second\n",
    )
    .unwrap();
    window.update(|_, cx| {
        app.update(cx, |a, _| {
            a.completion.scope = Some(dir.path().to_path_buf())
        })
    });
    type_commandbar(&mut window, "cat only-f");
    window.simulate_keystrokes("tab");
    let (old_stamp, actual_old_result) = window.update(|_, cx| {
        let a = app.read(cx);
        let context = omnipanel_app_core::command_completion::Context {
            input: a.command_input.read(cx).value().to_string(),
            cursor: a.command_input.read(cx).cursor(),
            cwd: a.term().unwrap().prompt.cwd.clone().unwrap(),
            local: true,
        };
        (
            a.completion.stamp.clone().unwrap(),
            omnipanel_app_core::command_completion::paths(&context, Some(dir.path())).unwrap(),
        )
    });
    let second = window.update(|w, cx| {
        app.update(cx, |a, cx| {
            let id = a
                .workspace
                .open_terminal(omnipanel_app_core::LOCAL_SHELL_ID, "Local second");
            let mut s = crate::terminal_session::TerminalSession::new(
                omnipanel_app_core::LOCAL_SHELL_ID,
                100,
                28,
            );
            s.ssh = Some(second_link.clone());
            s.vt.advance(&initial);
            s.prompt
                .on_pty_bytes(&initial, &s.vt.snapshot().plain_text(), false);
            s.input_mode = omnipanel_app_core::ai::TerminalInputMode::External;
            a.sessions.insert(id, s);
            a.select_tab(id, w, cx);
            id
        })
    });
    draw(&mut window);
    external_mode(&mut window, &app);
    let _initial_resize_redraw = captured(&rt, &second_link);
    type_commandbar(&mut window, "cat only-s");
    window.simulate_keystrokes("tab");
    // Deliberately deliver the REAL old directory result after changing tabs.
    window.update(|_, cx| {
        app.update(cx, |a, cx| {
            a.publish_completion(old_stamp, Ok(actual_old_result), cx)
        })
    });
    finish_completion(&mut window);
    window.update(|_, cx| {
        let a = app.read(cx);
        assert_eq!(a.active_id(), Some(second));
        assert_eq!(
            a.completion
                .rows
                .iter()
                .map(|r| r.label.as_str())
                .collect::<Vec<_>>(),
            vec!["only-second.txt"]
        );
    });
    window.simulate_keystrokes("enter");
    assert!(captured(&rt, &first_link).is_empty());
    assert!(captured(&rt, &second_link).is_empty());
    assert_eq!(first_link.write_attempt_count(), 0);
    assert_eq!(second_link.write_attempt_count(), 0);
    window.update(|w, cx| {
        app.update(cx, |a, cx| {
            assert_eq!(a.sessions[&first].command_draft, "cat only-f");
            assert_eq!(a.sessions[&second].command_draft, "cat only-second.txt");
            a.select_tab(first, w, cx);
        })
    });
    draw(&mut window);
    external_mode(&mut window, &app);
    window.simulate_keystrokes("tab");
    window.update(|_, cx| app.update(cx, |a, _| a.term_mut().unwrap().renew_generation()));
    finish_completion(&mut window);
    window.update(|_, cx| {
        let a = app.read(cx);
        assert!(
            a.completion.rows.is_empty(),
            "old generation must never publish"
        );
        assert_eq!(a.command_input.read(cx).value(), "cat only-f");
    });
    window.simulate_keystrokes("enter");
    assert!(captured(&rt, &first_link).is_empty());
    window.update(|_, cx| app.update(cx, |a, cx| a.shutdown_sessions(cx)));
}

fn real_font_context() -> gpui::TestAppContext {
    gpui::TestAppContext::build_with_text_system(
        gpui::TestDispatcher::new(0),
        Some("terminal-settings-real-host-fonts"),
        Arc::new(gpui_text::CosmicTextSystem::new(crate::theme::MONO_FONT)),
    )
}
fn open_real_settings(window: &mut gpui::VisualTestContext, app: &Entity<NativeApp>) {
    click(window, "terminal-operations");
    window.simulate_keystrokes("down down down down down down down enter");
    draw(window);
    assert!(
        window.debug_bounds("terminal-settings-panel").is_some(),
        "normal operations menu opens actual settings"
    );
    window.update(|w, cx| {
        let a = app.read(cx);
        assert!(a.settings.open);
        assert!(!a.add_dialog_open);
        assert!(a.settings.family.read(cx).focus_handle(cx).is_focused(w));
    });
}
fn settings_field(window: &mut gpui::VisualTestContext, selector: &'static str, value: &str) {
    click(window, selector);
    window.simulate_keystrokes("ctrl-a");
    window.update(|_, cx| cx.write_to_clipboard(ClipboardItem::new_string(value.into())));
    window.simulate_keystrokes("ctrl-v");
    draw(window);
}
#[gpui::test]
fn settings_real_fields_cancel_invalid_save_restart_scope_epoch_and_real_font_pty_metrics(
    _cx: &mut gpui::TestAppContext,
) {
    let mut cx = real_font_context();
    let rt = runtime();
    let dir = tempfile::tempdir().unwrap();
    let home = dir.path().join("shell-home");
    let aroot = home.join("public-a");
    let broot = home.join("public-b");
    std::fs::create_dir_all(&aroot).unwrap();
    std::fs::create_dir_all(&broot).unwrap();
    std::fs::write(aroot.join("only-a 中文.txt"), "public A\n").unwrap();
    std::fs::write(broot.join("only-b.txt"), "public B\n").unwrap();
    let (mut window, app, link) = open(&mut cx, &rt, dir.path());
    external_mode(&mut window, &app);
    let _ = captured(&rt, &link);
    let (old, old_cols, old_rows) = window.update(|_, cx| {
        let a = app.read(cx);
        assert!(a.settings.env.is_none());
        assert!(a.completion.scope.is_none());
        (
            a.typography.clone(),
            a.term().unwrap().term_cols,
            a.term().unwrap().term_rows,
        )
    });
    type_commandbar(&mut window, "cat ");
    window.simulate_keystrokes("tab");
    finish_completion(&mut window);
    window.update(|_, cx| {
        let a = app.read(cx);
        assert!(a.completion.rows.is_empty());
        assert!(a.completion.message.contains("终端设置"));
    });
    window.simulate_keystrokes("escape");
    open_real_settings(&mut window, &app);
    window.simulate_keystrokes("ctrl-r ctrl-f ctrl-shift-n down tab");
    draw(&mut window);
    window.update(|w, cx| {
        let a = app.read(cx);
        assert!(a.settings.open);
        assert!(!a.history.open && !a.search.open && !a.add_dialog_open);
        assert!(
            [
                &a.settings.family,
                &a.settings.size,
                &a.settings.line,
                &a.settings.root
            ]
            .iter()
            .any(|i| i.read(cx).focus_handle(cx).is_focused(w)),
            "Tab keeps modal field focus"
        );
    });
    settings_field(&mut window, "settings-font-size", "18");
    settings_field(
        &mut window,
        "settings-completion-root",
        aroot.to_str().unwrap(),
    );
    window.simulate_keystrokes("enter");
    assert_eq!(
        link.write_attempt_count(),
        0,
        "settings field Enter/paste cannot leak to PTY"
    );
    window.simulate_keystrokes("escape");
    window.update(|_, cx| assert_eq!(app.read(cx).typography, old));
    assert!(
        !dir.path()
            .join("native-data/terminal-settings.json")
            .exists()
    );
    open_real_settings(&mut window, &app);
    settings_field(&mut window, "settings-font-size", "999");
    click(&mut window, "settings-save");
    window.update(|_, cx| {
        let a = app.read(cx);
        assert!(a.settings.open);
        assert!(a.settings.error.as_ref().unwrap().contains("字号"));
        assert_eq!(a.typography, old);
    });
    settings_field(
        &mut window,
        "settings-font-family",
        "NO-SUCH-INSTALLED-PUBLIC-FONT",
    );
    settings_field(&mut window, "settings-font-size", "18");
    click(&mut window, "settings-save");
    window.update(|_, cx| {
        assert!(
            app.read(cx)
                .settings
                .error
                .as_ref()
                .unwrap()
                .contains("未安装")
        )
    });
    settings_field(&mut window, "settings-font-family", "Liberation Mono");
    settings_field(&mut window, "settings-line-height", "1.8");
    settings_field(&mut window, "settings-completion-root", "relative/path");
    click(&mut window, "settings-save");
    window.update(|_, cx| {
        assert!(
            app.read(cx)
                .settings
                .error
                .as_ref()
                .unwrap()
                .contains("绝对")
        )
    });
    settings_field(
        &mut window,
        "settings-completion-root",
        aroot.to_str().unwrap(),
    );
    click(&mut window, "settings-save");
    window.run_until_parked();
    draw(&mut window);
    let (cols, rows, new) = window.update(|w, cx| {
        let a = app.read(cx);
        assert!(!a.settings.open);
        assert_eq!(a.completion.scope.as_deref(), Some(aroot.as_path()));
        assert_eq!(a.typography.family, "Liberation Mono");
        assert!(a.typography.cell_width > old.cell_width);
        assert!(a.typography.cell_height > old.cell_height);
        assert_eq!(a.terminal.read(cx).typography, a.typography);
        assert!(a.command_input.read(cx).focus_handle(cx).is_focused(w));
        let t = &a.typography;
        let run = gpui::TextRun {
            len: 6,
            font: gpui::font(t.family.clone()),
            color: crate::theme::term_fg().into(),
            ..Default::default()
        };
        let shaped = w
            .text_system()
            .shape_line("MMMMMM".into(), px(t.size), &[run], None);
        assert!(
            (shaped.width / px(1.) - 6. * t.cell_width).abs() < 0.1,
            "actual host-font TextLayout and grid advance agree"
        );
        assert_ne!(
            cx.text_system()
                .resolve_font(&gpui::font(old.family.clone())),
            cx.text_system().resolve_font(&gpui::font(t.family.clone())),
            "family changes actual resolved font, not only UI label"
        );
        (
            a.term().unwrap().term_cols,
            a.term().unwrap().term_rows,
            t.clone(),
        )
    });
    assert!(
        cols < old_cols && rows < old_rows,
        "new actual font metrics change VT dimensions"
    );
    assert_eq!(
        link.write_attempt_count(),
        0,
        "saving fonts/scope never writes terminal input"
    );
    let _font_resize_redraw = captured(&rt, &link);
    type_commandbar(&mut window, "stty size");
    window.simulate_keystrokes("enter");
    let out = sync_pty(&mut window, &app, &rt, &link);
    assert!(
        out.contains(&format!("{rows} {cols}\r\n")),
        "actual kernel PTY follows measured font viewport: {out:?}"
    );
    type_commandbar(&mut window, "printf 'METRIC甲 end\\n'");
    window.simulate_keystrokes("enter");
    sync_pty(&mut window, &app, &rt, &link);
    draw(&mut window);
    let (start, end) = window.update(|_, cx| {
        let a = app.read(cx);
        let doc = a.term().unwrap().document.selection.borrow();
        let g = &doc.geometry[&crate::document_selection::LIVE_BLOCK];
        assert_eq!(g.cell_width, new.cell_width);
        assert_eq!(g.cell_height, new.cell_height);
        let (row, col) = g
            .snapshot
            .cells
            .iter()
            .enumerate()
            .find_map(|(row, cells)| {
                let chars: String = cells.iter().map(|c| c.ch).collect();
                chars.starts_with("METRIC甲 end").then_some((row, 0))
            })
            .expect("actual stdout available for hit test");
        (
            point(
                g.bounds.left() + px((col as f32 + 0.25) * g.cell_width),
                g.bounds.top() + px((row as f32 + 0.5) * g.cell_height),
            ),
            point(
                g.bounds.left() + px((col as f32 + 7.25) * g.cell_width),
                g.bounds.top() + px((row as f32 + 0.5) * g.cell_height),
            ),
        )
    });
    window.simulate_mouse_down(start, MouseButton::Left, Modifiers::default());
    window.simulate_mouse_move(end, MouseButton::Left, Modifiers::default());
    window.simulate_mouse_up(end, MouseButton::Left, Modifiers::default());
    draw(&mut window);
    window.update(|_, cx| {
        assert!(
            app.read(cx)
                .term()
                .unwrap()
                .document
                .selection
                .borrow()
                .text()
                .unwrap()
                .contains("METRIC甲"),
            "selection uses the new real cell geometry"
        )
    });
    eprintln!(
        "PUBLIC real installed-font evidence: {} {}px cell {:.5}x{:.5} viewport {}x{} -> {} {}px cell {:.5}x{:.5} viewport {}x{}; real kernel stty matched {} {}; new-geometry actual stdout selection METRIC甲 passed",
        old.family,
        old.size,
        old.cell_width,
        old.cell_height,
        old_cols,
        old_rows,
        new.family,
        new.size,
        new.cell_width,
        new.cell_height,
        cols,
        rows,
        rows,
        cols
    );
    // Clear selection through actual field editing; then use actual cd/OSC cwd.
    type_commandbar(&mut window, "cd public-a");
    window.simulate_keystrokes("enter");
    sync_pty(&mut window, &app, &rt, &link);
    type_commandbar(&mut window, "cat ");
    window.simulate_keystrokes("tab");
    let (stamp, actual_paths) = window.update(|_, cx| {
        let a = app.read(cx);
        let context = omnipanel_app_core::command_completion::Context {
            input: a.command_input.read(cx).value().into(),
            cursor: a.command_input.read(cx).cursor(),
            cwd: a.term().unwrap().prompt.cwd.clone().unwrap(),
            local: true,
        };
        (
            a.completion.stamp.clone().unwrap(),
            omnipanel_app_core::command_completion::paths(&context, Some(&aroot)).unwrap(),
        )
    });
    open_real_settings(&mut window, &app);
    settings_field(
        &mut window,
        "settings-completion-root",
        broot.to_str().unwrap(),
    );
    click(&mut window, "settings-save");
    type_commandbar(&mut window, "cat ");
    window.simulate_keystrokes("tab");
    window.update(|_, cx| {
        app.update(cx, |a, cx| {
            a.publish_completion(stamp, Ok(actual_paths), cx)
        })
    });
    finish_completion(&mut window);
    window.update(|_, cx| {
        let a = app.read(cx);
        assert!(
            a.completion.rows.is_empty(),
            "scope A response must not publish under scope B"
        );
        assert!(a.completion.message.contains("超出"));
    });
    window.simulate_keystrokes("escape");
    type_commandbar(&mut window, "cd ../public-b");
    window.simulate_keystrokes("enter");
    sync_pty(&mut window, &app, &rt, &link);
    type_commandbar(&mut window, "cat ");
    window.simulate_keystrokes("tab");
    finish_completion(&mut window);
    window.update(|_, cx| {
        assert_eq!(
            app.read(cx)
                .completion
                .rows
                .iter()
                .map(|r| r.label.as_str())
                .collect::<Vec<_>>(),
            vec!["only-b.txt"]
        )
    });
    window.simulate_keystrokes("escape");
    open_real_settings(&mut window, &app);
    click(&mut window, "settings-reset");
    window.update(|_, cx| {
        let a = app.read(cx);
        assert_eq!(a.settings.size.read(cx).value(), "12");
        assert!(a.settings.root.read(cx).value().is_empty());
        assert_eq!(a.typography, new);
    });
    click(&mut window, "settings-cancel");
    window.update(|_, cx| app.update(cx, |a, cx| a.shutdown_sessions(cx)));
    let (mut second, restarted, second_link) = open(&mut cx, &rt, dir.path());
    external_mode(&mut second, &restarted);
    second.update(|_, cx| {
        let a = restarted.read(cx);
        assert_eq!(a.typography, new);
        assert_eq!(a.completion.scope.as_deref(), Some(broot.as_path()));
    });
    type_commandbar(&mut second, "cd public-b");
    second.simulate_keystrokes("enter");
    sync_pty(&mut second, &restarted, &rt, &second_link);
    type_commandbar(&mut second, "cat ");
    second.simulate_keystrokes("tab");
    finish_completion(&mut second);
    second.update(|_, cx| assert_eq!(restarted.read(cx).completion.rows[0].label, "only-b.txt"));
    second.update(|_, cx| restarted.update(cx, |a, cx| a.shutdown_sessions(cx)));
}

#[gpui::test]
fn settings_cursor_blink_style_scrollback_apply_trim_and_restart(_cx: &mut gpui::TestAppContext) {
    use omnipanel_app_core::terminal_settings::CursorStyle;
    let mut cx = real_font_context();
    let rt = runtime();
    let dir = tempfile::tempdir().unwrap();
    let (mut window, app, link) = open(&mut cx, &rt, dir.path());
    let _ = captured(&rt, &link);
    window.update(|w, cx| {
        assert_eq!(
            app.read(cx).term().unwrap().input_mode,
            omnipanel_app_core::ai::TerminalInputMode::Interactive
        );
        app.update(cx, |a, cx| a.restore_terminal_key_focus(w, cx));
    });
    window.update(|_, cx| {
        let a = app.read(cx);
        assert_eq!(a.settings.applied.cursor_style, CursorStyle::Bar);
        assert!(a.settings.applied.cursor_blink);
        assert_eq!(a.settings.applied.scrollback_lines, 10_000);
        assert_eq!(a.term().unwrap().vt.history_limit(), 10_000);
    });
    open_real_settings(&mut window, &app);
    click(&mut window, "settings-cursor-underline");
    click(&mut window, "settings-cursor-blink-off");
    click(&mut window, "settings-scrollback-1000");
    window.simulate_keystrokes("escape");
    window.update(|_, cx| {
        let a = app.read(cx);
        assert!(!a.settings.open);
        assert_eq!(a.settings.applied.cursor_style, CursorStyle::Bar);
        assert!(a.settings.applied.cursor_blink);
        assert_eq!(a.settings.applied.scrollback_lines, 10_000);
        assert_eq!(a.term().unwrap().vt.history_limit(), 10_000);
    });
    open_real_settings(&mut window, &app);
    click(&mut window, "settings-cursor-block");
    click(&mut window, "settings-cursor-blink-off");
    click(&mut window, "settings-scrollback-1000");
    click(&mut window, "settings-save");
    draw(&mut window);
    window.update(|w, cx| {
        let a = app.read(cx);
        assert!(!a.settings.open);
        assert_eq!(a.settings.applied.cursor_style, CursorStyle::Block);
        assert!(!a.settings.applied.cursor_blink);
        assert_eq!(a.settings.applied.scrollback_lines, 1_000);
        assert_eq!(a.term().unwrap().vt.history_limit(), 1_000);
        let t = a.terminal.read(cx);
        assert_eq!(t.cursor_style, CursorStyle::Block);
        assert!(!t.cursor_blink);
    });
    window.update(|w, cx| app.update(cx, |a, cx| a.restore_terminal_key_focus(w, cx)));
    draw(&mut window);
    window.update(|w, cx| {
        let a = app.read(cx);
        assert!(a.terminal.read(cx).focus.is_focused(w));
        let paint = a
            .terminal
            .read(cx)
            .last_cursor_paint
            .clone()
            .expect("focused block cursor is painted");
        assert_eq!(paint.style, CursorStyle::Block);
        assert!(paint.lit);
        assert!((paint.width - a.typography.cell_width).abs() < 0.01);
        assert!((paint.height - a.typography.cell_height).abs() < 0.01);
    });
    assert_eq!(link.write_attempt_count(), 0, "cursor/scrollback save must not write PTY");
    window.update(|w, cx| app.update(cx, |a, cx| a.restore_terminal_key_focus(w, cx)));
    draw(&mut window);
    window.simulate_input("seq -f 'SB%04g' 1 1200");
    window.simulate_keystrokes("enter");
    let out = sync_pty(&mut window, &app, &rt, &link);
    assert!(out.contains("SB1200"), "actual PTY produced the scrollback sample: {out:?}");
    window.update(|_, cx| {
        let vt = &app.read(cx).term().unwrap().vt;
        assert_eq!(vt.history_limit(), 1_000);
        assert!(
            vt.history_len() <= 1_000,
            "live VT scrollback must follow the saved cap {}",
            vt.history_len()
        );
        let text: String = vt
            .document_snapshot()
            .cells
            .iter()
            .map(|row| row.iter().map(|c| c.ch).collect::<String>())
            .collect();
        assert!(!text.contains("SB0001"), "oldest lines must be evicted: prefix {:?}", &text[..text.len().min(80)]);
        assert!(text.contains("SB1200"), "latest PTY output must remain");
    });
    window.update(|w, cx| app.update(cx, |a, cx| a.restore_terminal_key_focus(w, cx)));
    draw(&mut window);
    // Blink off stays lit across a full official 1s period.
    for _ in 0..4 {
        let executor = window.update(|_, cx| cx.background_executor().clone());
        executor.advance_clock(Duration::from_millis(500));
        window.run_until_parked();
        draw(&mut window);
        window.update(|_, cx| {
            let paint = app
                .read(cx)
                .terminal
                .read(cx)
                .last_cursor_paint
                .as_ref()
                .expect("blink-off cursor stays painted");
            assert!(paint.lit, "cursor_blink=false must not hide the cursor");
            assert_eq!(paint.style, CursorStyle::Block);
        });
    }
    open_real_settings(&mut window, &app);
    click(&mut window, "settings-cursor-bar");
    click(&mut window, "settings-cursor-blink-on");
    click(&mut window, "settings-save");
    draw(&mut window);
    window.update(|w, cx| app.update(cx, |a, cx| a.restore_terminal_key_focus(w, cx)));
    draw(&mut window);
    let first = window.update(|_, cx| {
        app.read(cx)
            .terminal
            .read(cx)
            .last_cursor_paint
            .clone()
            .expect("blinking bar cursor")
    });
    assert_eq!(first.style, CursorStyle::Bar);
    assert!((first.width - 2.).abs() < 0.01);
    assert!(first.lit);
    let executor = window.update(|_, cx| cx.background_executor().clone());
    executor.advance_clock(Duration::from_millis(500));
    window.run_until_parked();
    draw(&mut window);
    let second = window.update(|_, cx| {
        app.read(cx)
            .terminal
            .read(cx)
            .last_cursor_paint
            .clone()
            .expect("blink phase")
    });
    assert_eq!(second.style, CursorStyle::Bar);
    assert!(!second.lit, "official 1s step-end blink hides after 500ms");
    window.update(|_, cx| app.update(cx, |a, cx| a.shutdown_sessions(cx)));
    let (mut second_win, restarted, _link) = open(&mut cx, &rt, dir.path());
    second_win.update(|_, cx| {
        let a = restarted.read(cx);
        assert_eq!(a.settings.applied.cursor_style, CursorStyle::Bar);
        assert!(a.settings.applied.cursor_blink);
        assert_eq!(a.settings.applied.scrollback_lines, 1_000);
        assert_eq!(a.term().unwrap().vt.history_limit(), 1_000);
        let t = a.terminal.read(cx);
        assert_eq!(t.cursor_style, CursorStyle::Bar);
        assert!(t.cursor_blink);
    });
    second_win.update(|_, cx| restarted.update(cx, |a, cx| a.shutdown_sessions(cx)));
}

fn settings_file_stamp(path: &std::path::Path) -> (Vec<u8>, std::time::SystemTime) {
    (
        std::fs::read(path).unwrap(),
        std::fs::metadata(path).unwrap().modified().unwrap(),
    )
}

fn click_center(window: &mut gpui::VisualTestContext, selector: &'static str) {
    let bounds = window
        .debug_bounds(selector)
        .unwrap_or_else(|| panic!("missing {selector}"));
    let p = bounds.center();
    window.simulate_mouse_down(p, MouseButton::Left, Modifiers::default());
    window.simulate_mouse_up(p, MouseButton::Left, Modifiers::default());
    draw(window);
}

fn assert_settings_buttons_do_not_overlap(window: &mut gpui::VisualTestContext) {
    let names = [
        "settings-reset",
        "settings-cancel",
        "settings-save",
    ];
    let bounds: Vec<_> = names
        .iter()
        .map(|n| {
            (
                *n,
                window
                    .debug_bounds(n)
                    .unwrap_or_else(|| panic!("missing {n}")),
            )
        })
        .collect();
    for (i, (a, ba)) in bounds.iter().enumerate() {
        for (b, bb) in bounds.iter().skip(i + 1) {
            let overlap = ba.origin.x < bb.origin.x + bb.size.width
                && bb.origin.x < ba.origin.x + ba.size.width
                && ba.origin.y < bb.origin.y + bb.size.height
                && bb.origin.y < ba.origin.y + ba.size.height;
            assert!(
                !overlap,
                "settings footer hit targets overlap: {a}={ba:?} {b}={bb:?}"
            );
        }
    }
}

/// 143828 desktop Cancel wrote and applied the unsaved draft. This covers
/// Cancel/Escape with a file that already has saved values, and a first-run
/// home where Cancel must not create the file.
#[gpui::test]
fn settings_cancel_and_escape_discard_draft_without_write_or_apply(
    _cx: &mut gpui::TestAppContext,
) {
    use omnipanel_app_core::terminal_settings::{
        self as store, CursorStyle, TerminalSettings,
    };
    let mut cx = real_font_context();
    let rt = runtime();
    let dir = tempfile::tempdir().unwrap();
    let data = dir.path().join("native-data");
    std::fs::create_dir_all(&data).unwrap();
    let mut saved = TerminalSettings::default();
    saved.font_family = "DejaVu Sans Mono".into();
    saved.font_size = 12.0;
    saved.line_height = 1.4;
    saved.cursor_style = CursorStyle::Underline;
    saved.cursor_blink = true;
    saved.scrollback_lines = 5_000;
    store::save(&data, &saved).unwrap();
    let path = store::settings_path(&data);
    let original = settings_file_stamp(&path);

    let (mut window, app, link) = open(&mut cx, &rt, dir.path());
    let _ = captured(&rt, &link);
    window.update(|_, cx| {
        let a = app.read(cx);
        assert_eq!(a.settings.applied.cursor_style, CursorStyle::Underline);
        assert!(a.settings.applied.cursor_blink);
        assert_eq!(a.settings.applied.scrollback_lines, 5_000);
        assert!(!a.settings.applied.copy_on_select);
        assert!((a.typography.size - 12.0).abs() < 0.01);
        assert_eq!(a.term().unwrap().vt.history_limit(), 5_000);
        let t = a.terminal.read(cx);
        assert_eq!(t.cursor_style, CursorStyle::Underline);
        assert!(t.cursor_blink);
        assert!(!t.copy_on_select);
    });

    open_real_settings(&mut window, &app);
    assert_settings_buttons_do_not_overlap(&mut window);
    click(&mut window, "settings-cursor-block");
    click(&mut window, "settings-cursor-blink-off");
    click(&mut window, "settings-scrollback-1000");
    click(&mut window, "settings-copy-on-select-on");
    settings_field(&mut window, "settings-font-size", "18");
    window.update(|_, cx| {
        let a = app.read(cx);
        assert_eq!(a.settings.cursor_style, CursorStyle::Block);
        assert!(!a.settings.cursor_blink);
        assert_eq!(a.settings.scrollback_lines, 1_000);
        assert!(a.settings.copy_on_select);
        assert_eq!(a.settings.size.read(cx).value(), "18");
        // Draft is not applied before an explicit save.
        assert!(!a.settings.applied.copy_on_select);
        assert_eq!(a.settings.applied.cursor_style, CursorStyle::Underline);
        assert_eq!(a.term().unwrap().vt.history_limit(), 5_000);
        let t = a.terminal.read(cx);
        assert_eq!(t.cursor_style, CursorStyle::Underline);
        assert!(t.cursor_blink);
        assert!((a.typography.size - 12.0).abs() < 0.01);
    });
    click_center(&mut window, "settings-cancel");
    window.update(|_, cx| {
        let a = app.read(cx);
        assert!(!a.settings.open);
        assert_eq!(a.settings.applied, saved);
        assert_eq!(a.settings.cursor_style, CursorStyle::Underline);
        assert!(a.settings.cursor_blink);
        assert_eq!(a.settings.scrollback_lines, 5_000);
        assert!(!a.settings.copy_on_select);
        assert!(!a.settings.applied.copy_on_select);
        assert_eq!(a.settings.size.read(cx).value(), "12");
        assert_eq!(a.term().unwrap().vt.history_limit(), 5_000);
        let t = a.terminal.read(cx);
        assert_eq!(t.cursor_style, CursorStyle::Underline);
        assert!(t.cursor_blink);
        assert!(!t.copy_on_select);
        assert!((a.typography.size - 12.0).abs() < 0.01);
    });
    assert_eq!(settings_file_stamp(&path), original, "Cancel must not rewrite terminal-settings.json");

    open_real_settings(&mut window, &app);
    window.update(|_, cx| {
        let a = app.read(cx);
        assert_eq!(a.settings.cursor_style, CursorStyle::Underline);
        assert!(a.settings.cursor_blink);
        assert_eq!(a.settings.scrollback_lines, 5_000);
        assert!(!a.settings.copy_on_select);
        assert_eq!(a.settings.size.read(cx).value(), "12");
    });
    click(&mut window, "settings-cursor-block");
    click(&mut window, "settings-cursor-blink-off");
    click(&mut window, "settings-scrollback-1000");
    click(&mut window, "settings-copy-on-select-on");
    settings_field(&mut window, "settings-font-size", "18");
    window.simulate_keystrokes("escape");
    draw(&mut window);
    window.update(|_, cx| {
        let a = app.read(cx);
        assert!(!a.settings.open);
        assert_eq!(a.settings.applied, saved);
        assert_eq!(a.settings.cursor_style, CursorStyle::Underline);
        assert!(a.settings.cursor_blink);
        assert_eq!(a.settings.scrollback_lines, 5_000);
        assert!(!a.settings.copy_on_select);
        assert!(!a.settings.applied.copy_on_select);
        assert_eq!(a.settings.size.read(cx).value(), "12");
        assert_eq!(a.term().unwrap().vt.history_limit(), 5_000);
        let t = a.terminal.read(cx);
        assert_eq!(t.cursor_style, CursorStyle::Underline);
        assert!(t.cursor_blink);
        assert!(!t.copy_on_select);
        assert!((a.typography.size - 12.0).abs() < 0.01);
    });
    assert_eq!(settings_file_stamp(&path), original, "Escape must not rewrite terminal-settings.json");

    open_real_settings(&mut window, &app);
    click(&mut window, "settings-cursor-block");
    click(&mut window, "settings-cursor-blink-off");
    click(&mut window, "settings-scrollback-1000");
    click(&mut window, "settings-copy-on-select-on");
    click(&mut window, "settings-save");
    window.update(|_, cx| {
        let a = app.read(cx);
        assert!(!a.settings.open);
        assert_eq!(a.settings.applied.cursor_style, CursorStyle::Block);
        assert!(!a.settings.applied.cursor_blink);
        assert_eq!(a.settings.applied.scrollback_lines, 1_000);
        assert!(a.settings.applied.copy_on_select);
        assert_eq!(a.term().unwrap().vt.history_limit(), 1_000);
        let t = a.terminal.read(cx);
        assert_eq!(t.cursor_style, CursorStyle::Block);
        assert!(!t.cursor_blink);
        assert!(t.copy_on_select);
    });
    let after_save = store::load(&data).unwrap();
    assert_eq!(after_save.cursor_style, CursorStyle::Block);
    assert!(!after_save.cursor_blink);
    assert_eq!(after_save.scrollback_lines, 1_000);
    assert!(after_save.copy_on_select);
    assert_ne!(settings_file_stamp(&path), original);
    window.update(|_, cx| app.update(cx, |a, cx| a.shutdown_sessions(cx)));

    // First-run home: Cancel must not create the file.
    let dir2 = tempfile::tempdir().unwrap();
    let (mut window2, app2, link2) = open(&mut cx, &rt, dir2.path());
    let _ = captured(&rt, &link2);
    let path2 = dir2.path().join("native-data/terminal-settings.json");
    assert!(!path2.exists());
    open_real_settings(&mut window2, &app2);
    click(&mut window2, "settings-cursor-block");
    click(&mut window2, "settings-cursor-blink-off");
    click(&mut window2, "settings-scrollback-1000");
    click(&mut window2, "settings-copy-on-select-on");
    click_center(&mut window2, "settings-cancel");
    assert!(!path2.exists(), "Cancel must not create terminal-settings.json");
    window2.update(|_, cx| {
        let a = app2.read(cx);
        assert!(!a.settings.open);
        assert_eq!(a.settings.applied.cursor_style, CursorStyle::Bar);
        assert!(a.settings.applied.cursor_blink);
        assert_eq!(a.settings.applied.scrollback_lines, 10_000);
        assert!(!a.settings.applied.copy_on_select);
        assert!(!a.settings.copy_on_select);
        assert_eq!(a.settings.cursor_style, CursorStyle::Bar);
        assert_eq!(a.term().unwrap().vt.history_limit(), 10_000);
        let t = a.terminal.read(cx);
        assert_eq!(t.cursor_style, CursorStyle::Bar);
        assert!(t.cursor_blink);
    });
    window2.update(|_, cx| app2.update(cx, |a, cx| a.shutdown_sessions(cx)));
}

/// Official 0.8.70 terminalCopyOnSelect defaults off. Enabling it copies a
/// finalized document selection with no extra notice; disabling leaves the
/// clipboard alone. Explicit Copy still works when the setting is off.
#[gpui::test]
fn copy_on_select_copies_only_when_enabled(_cx: &mut gpui::TestAppContext) {
    let mut cx = real_font_context();
    let rt = runtime();
    let dir = tempfile::tempdir().unwrap();
    let (mut window, app, link) = open(&mut cx, &rt, dir.path());
    let _ = captured(&rt, &link);
    external_mode(&mut window, &app);
    type_commandbar(&mut window, "printf 'COPYSEL-MARKER end\\n'");
    window.simulate_keystrokes("enter");
    sync_pty(&mut window, &app, &rt, &link);
    draw(&mut window);
    let (start, end) = window.update(|_, cx| {
        let a = app.read(cx);
        let doc = a.term().unwrap().document.selection.borrow();
        let g = &doc.geometry[&crate::document_selection::LIVE_BLOCK];
        let (row, col) = g
            .snapshot
            .cells
            .iter()
            .enumerate()
            .find_map(|(row, cells)| {
                let chars: String = cells.iter().map(|c| c.ch).collect();
                chars
                    .find("COPYSEL-MARKER")
                    .map(|col| (row, col))
            })
            .expect("actual stdout available for hit test");
        (
            point(
                g.bounds.left() + px((col as f32 + 0.25) * g.cell_width),
                g.bounds.top() + px((row as f32 + 0.5) * g.cell_height),
            ),
            point(
                g.bounds.left() + px((col as f32 + 14.25) * g.cell_width),
                g.bounds.top() + px((row as f32 + 0.5) * g.cell_height),
            ),
        )
    });
    window.update(|_, cx| {
        assert!(!app.read(cx).settings.applied.copy_on_select);
        cx.write_to_clipboard(ClipboardItem::new_string("sentinel-copy-off".into()));
    });
    window.simulate_mouse_down(start, MouseButton::Left, Modifiers::default());
    window.simulate_mouse_move(end, MouseButton::Left, Modifiers::default());
    window.simulate_mouse_up(end, MouseButton::Left, Modifiers::default());
    draw(&mut window);
    window.update(|_, cx| {
        let selected = app
            .read(cx)
            .term()
            .unwrap()
            .document
            .selection
            .borrow()
            .text()
            .unwrap_or_default();
        assert!(
            selected.contains("COPYSEL-MARKER"),
            "selection missing marker: {selected:?}"
        );
        assert_eq!(
            cx.read_from_clipboard().and_then(|i| i.text()).as_deref(),
            Some("sentinel-copy-off"),
            "default off must not auto-copy"
        );
        assert!(!app.read(cx).terminal.read(cx).copy_on_select);
    });

    window.update(|w, cx| {
        app.update(cx, |a, cx| a.open_terminal_settings(w, cx));
    });
    draw(&mut window);
    window.update(|_, cx| assert!(app.read(cx).settings.open));
    click(&mut window, "settings-copy-on-select-on");
    click(&mut window, "settings-save");
    window.update(|_, cx| {
        assert!(app.read(cx).settings.applied.copy_on_select);
        assert!(app.read(cx).terminal.read(cx).copy_on_select);
        let saved = omnipanel_app_core::terminal_settings::load(
            &dir.path().join("native-data"),
        )
        .unwrap();
        assert!(saved.copy_on_select);
        cx.write_to_clipboard(ClipboardItem::new_string("sentinel-copy-on".into()));
    });
    window.simulate_mouse_down(start, MouseButton::Left, Modifiers::default());
    window.simulate_mouse_move(end, MouseButton::Left, Modifiers::default());
    window.simulate_mouse_up(end, MouseButton::Left, Modifiers::default());
    draw(&mut window);
    window.update(|_, cx| {
        let clip = cx
            .read_from_clipboard()
            .and_then(|i| i.text())
            .unwrap_or_default();
        assert!(
            clip.contains("COPYSEL-MARKER"),
            "enabled copy-on-select should write clipboard, got {clip:?}"
        );
        assert_ne!(clip, "sentinel-copy-on");
    });

    window.update(|w, cx| {
        app.update(cx, |a, cx| a.open_terminal_settings(w, cx));
    });
    draw(&mut window);
    window.update(|_, cx| assert!(app.read(cx).settings.open));
    click(&mut window, "settings-copy-on-select-off");
    click(&mut window, "settings-save");
    window.update(|_, cx| {
        assert!(!app.read(cx).settings.applied.copy_on_select);
        assert!(!app.read(cx).terminal.read(cx).copy_on_select);
        cx.write_to_clipboard(ClipboardItem::new_string("sentinel-after-off".into()));
    });
    window.simulate_mouse_down(start, MouseButton::Left, Modifiers::default());
    window.simulate_mouse_move(end, MouseButton::Left, Modifiers::default());
    window.simulate_mouse_up(end, MouseButton::Left, Modifiers::default());
    draw(&mut window);
    window.update(|_, cx| {
        assert_eq!(
            cx.read_from_clipboard().and_then(|i| i.text()).as_deref(),
            Some("sentinel-after-off"),
            "disabling copy-on-select must stop auto-copy"
        );
    });
    // Re-select and use the same explicit Copy path the toolbar/keybind uses.
    window.update(|_, cx| {
        app.update(cx, |a, cx| a.copy_terminal_selection_for_test(cx));
        let clip = cx
            .read_from_clipboard()
            .and_then(|i| i.text())
            .unwrap_or_default();
        assert!(
            clip.contains("COPYSEL-MARKER"),
            "explicit copy must still work when copy-on-select is off, got {clip:?}"
        );
    });
    window.update(|_, cx| app.update(cx, |a, cx| a.shutdown_sessions(cx)));
}

/// Driver-style select_needle + maybe_copy_on_select. Settings save reanchors
/// the live suffix, so the hook selects a marker written after save — the
/// same situation as the Windows acceptance clip-on step.
#[gpui::test]
fn select_needle_copies_on_select_after_settings_save(_cx: &mut gpui::TestAppContext) {
    let mut cx = real_font_context();
    let rt = runtime();
    let dir = tempfile::tempdir().unwrap();
    let (mut window, app, link) = open(&mut cx, &rt, dir.path());
    let _ = captured(&rt, &link);
    external_mode(&mut window, &app);

    window.update(|w, cx| {
        app.update(cx, |a, cx| a.open_terminal_settings(w, cx));
    });
    draw(&mut window);
    click(&mut window, "settings-copy-on-select-on");
    click(&mut window, "settings-save");
    window.update(|_, cx| {
        assert!(app.read(cx).settings.applied.copy_on_select);
        assert!(!app.read(cx).settings.open);
    });

    type_commandbar(&mut window, "echo NEEDLE-COPY-MARKER");
    window.simulate_keystrokes("enter");
    sync_pty(&mut window, &app, &rt, &link);
    draw(&mut window);

    window.update(|_, cx| {
        cx.write_to_clipboard(ClipboardItem::new_string("sentinel-needle-on".into()));
        app.update(cx, |a, cx| {
            let selected = a.term().is_some_and(|s| {
                s.document
                    .selection
                    .borrow_mut()
                    .select_needle("NEEDLE-COPY-MARKER")
            });
            assert!(
                selected,
                "select_needle should find NEEDLE-COPY-MARKER in the post-save live document"
            );
            let text = a
                .term()
                .and_then(|s| s.document.selection.borrow().text())
                .unwrap_or_default();
            assert!(
                text.contains("NEEDLE-COPY-MARKER"),
                "document selection text missing marker: {text:?}"
            );
            assert!(
                a.maybe_copy_on_select(cx),
                "maybe_copy_on_select should write after save enabled it"
            );
        });
        let clip = cx
            .read_from_clipboard()
            .and_then(|i| i.text())
            .unwrap_or_default();
        assert!(
            clip.contains("NEEDLE-COPY-MARKER"),
            "select_needle copy-on-select should write clipboard, got {clip:?}"
        );
    });
    window.update(|_, cx| app.update(cx, |a, cx| a.shutdown_sessions(cx)));
}

/// Official 0.8.70 terminalHistoryPersist defaults on. Turning it off stops
/// new writes but keeps existing records until they are cleared.
#[gpui::test]
fn history_persist_off_skips_new_writes_and_keeps_existing(_cx: &mut gpui::TestAppContext) {
    let mut cx = real_font_context();
    let rt = runtime();
    let dir = tempfile::tempdir().unwrap();
    let (mut window, app, link) = open(&mut cx, &rt, dir.path());
    let _ = captured(&rt, &link);
    external_mode(&mut window, &app);
    window.update(|_, cx| {
        assert!(app.read(cx).settings.applied.history_persist);
    });
    type_commandbar(&mut window, "echo HIST-PERSIST-A");
    window.simulate_keystrokes("enter");
    sync_pty(&mut window, &app, &rt, &link);
    let first = window.update(|_, cx| {
        let a = app.read(cx);
        let sid = a.term().unwrap().history_session_id.clone();
        let rows = a
            .history
            .store
            .as_ref()
            .unwrap()
            .terminal_history_load_session(&sid)
            .unwrap();
        assert!(
            rows.iter().any(|r| r.command.contains("HIST-PERSIST-A")),
            "expected first command in history: {rows:?}"
        );
        rows.len()
    });
    assert!(first >= 1);

    window.update(|w, cx| {
        app.update(cx, |a, cx| a.open_terminal_settings(w, cx));
    });
    draw(&mut window);
    click(&mut window, "settings-history-persist-off");
    window.update(|_, cx| {
        let a = app.read(cx);
        assert!(!a.settings.history_persist);
        assert!(a.settings.applied.history_persist);
    });
    window.simulate_keystrokes("escape");
    draw(&mut window);
    window.update(|_, cx| {
        assert!(!app.read(cx).settings.open);
        assert!(app.read(cx).settings.applied.history_persist);
        assert!(app.read(cx).settings.history_persist);
        assert!(!dir.path().join("native-data/terminal-settings.json").exists());
    });

    window.update(|w, cx| {
        app.update(cx, |a, cx| a.open_terminal_settings(w, cx));
    });
    draw(&mut window);
    click(&mut window, "settings-history-persist-off");
    click(&mut window, "settings-save");
    window.update(|_, cx| {
        assert!(!app.read(cx).settings.open);
        assert!(!app.read(cx).settings.applied.history_persist);
        let saved = omnipanel_app_core::terminal_settings::load(&dir.path().join("native-data"))
            .unwrap();
        assert!(!saved.history_persist);
    });

    type_commandbar(&mut window, "echo HIST-PERSIST-B");
    window.simulate_keystrokes("enter");
    sync_pty(&mut window, &app, &rt, &link);
    window.update(|_, cx| {
        let a = app.read(cx);
        let sid = a.term().unwrap().history_session_id.clone();
        let rows = a
            .history
            .store
            .as_ref()
            .unwrap()
            .terminal_history_load_session(&sid)
            .unwrap();
        assert_eq!(
            rows.len(),
            first,
            "persist off must not write a new row: {rows:?}"
        );
        assert!(rows.iter().any(|r| r.command.contains("HIST-PERSIST-A")));
        assert!(!rows.iter().any(|r| r.command.contains("HIST-PERSIST-B")));
    });
    window.update(|_, cx| app.update(cx, |a, cx| a.shutdown_sessions(cx)));
}

fn open_provider_ui(w: &mut gpui::VisualTestContext, app: &Entity<NativeApp>) {
    click(w, "terminal-operations");
    w.simulate_keystrokes("down down down down down down down down enter");
    draw(w);
    w.update(|_, cx| assert!(app.read(cx).provider_settings.open));
    assert!(w.debug_bounds("provider-settings-panel").is_some());
}
fn wait_provider(
    w: &mut gpui::VisualTestContext,
    app: &Entity<NativeApp>,
    predicate: impl Fn(&NativeApp) -> bool,
) {
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(12);
    while std::time::Instant::now() < deadline {
        let executor = w.update(|_, cx| cx.background_executor().clone());
        executor.advance_clock(Duration::from_millis(16));
        w.run_until_parked();
        draw(w);
        if w.update(|_, cx| predicate(app.read(cx))) {
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(8));
    }
    w.update(|_, cx| {
        let a = app.read(cx);
        panic!(
            "public provider condition timeout: phase {:?}, pending {}, error {:?}",
            a.term().unwrap().agent_phase,
            a.term().unwrap().pending.is_some(),
            a.error
        )
    });
}
#[gpui::test]
fn provider_normal_ui_memory_key_actual_http_stream_official_approval_real_pty_and_cancel(
    cx: &mut gpui::TestAppContext,
) {
    use omnipanel_app_core::ai::protocol_fixture::{PUBLIC_TOKEN, ProtocolFixture};
    let rt = runtime();
    let fixture = rt.block_on(ProtocolFixture::spawn()).unwrap();
    let dir = tempfile::tempdir().unwrap();
    let (mut w, app, link) = open(cx, &rt, dir.path());
    external_mode(&mut w, &app);
    let _ = captured(&rt, &link);
    w.update(|_, cx| {
        app.update(cx, |a, cx| {
            let id = a.workspace.active_id().unwrap();
            a.start_pump(id, cx);
        })
    });
    open_provider_ui(&mut w, &app);
    settings_field(&mut w, "provider-key", PUBLIC_TOKEN);
    w.update(|_, cx| {
        cx.write_to_clipboard(ClipboardItem::new_string(
            "PUBLIC-NONSECRET-CLIPBOARD".into(),
        ))
    });
    w.simulate_keystrokes("ctrl-a ctrl-c");
    w.update(|_, cx| {
        assert_ne!(
            cx.read_from_clipboard().and_then(|i| i.text()).as_deref(),
            Some(PUBLIC_TOKEN),
            "masked field must not expose key through clipboard"
        )
    });
    w.simulate_keystrokes("ctrl-r ctrl-f ctrl-shift-n tab enter");
    assert_eq!(link.write_attempt_count(), 0);
    click(&mut w, "provider-cancel");
    assert!(!dir.path().join("native-data/ai-provider.json").exists());
    assert!(fixture.requests.lock().unwrap().is_empty());
    open_provider_ui(&mut w, &app);
    w.update(|_, cx| {
        assert!(
            app.read(cx)
                .provider_settings
                .key
                .read(cx)
                .value()
                .is_empty()
        )
    });
    settings_field(
        &mut w,
        "provider-endpoint",
        "http://user:secret@127.0.0.1:1/v1",
    );
    settings_field(&mut w, "provider-model", "public-tools");
    click(&mut w, "provider-save");
    w.update(|_, cx| assert!(app.read(cx).provider_settings.error.is_some()));
    settings_field(&mut w, "provider-endpoint", &fixture.endpoint);
    settings_field(&mut w, "provider-key", PUBLIC_TOKEN);
    click(&mut w, "provider-save");
    assert!(
        fixture.requests.lock().unwrap().is_empty(),
        "save cannot send/probe network"
    );
    assert_eq!(link.write_attempt_count(), 0);
    let data = std::fs::read_to_string(dir.path().join("native-data/ai-provider.json")).unwrap();
    assert!(!data.contains(PUBLIC_TOKEN));
    type_commandbar(&mut w, "# 请验证本轮公开协议两步工具");
    w.simulate_keystrokes("enter");
    wait_provider(&mut w, &app, |a| a.term().unwrap().pending.is_some());
    w.update(|_, cx| {
        let a = app.read(cx);
        let t = a.term().unwrap();
        assert!(t.ai_stream.contains("PUBLIC真实HTTP片段甲🙂"));
        assert!(t.ai_thinking.contains("PUBLIC协议思考"));
        assert_eq!(
            t.pending.as_ref().unwrap().command,
            "printf 'PROVIDER-%s\\n' FIRST"
        );
    });
    assert_eq!(
        link.write_attempt_count(),
        0,
        "HTTP tool proposal must wait for explicit actual UI approval"
    );
    click(&mut w, "ai-approve");
    wait_provider(&mut w, &app, |a| {
        a.term()
            .unwrap()
            .pending
            .as_ref()
            .is_some_and(|p| p.command.contains("SECOND"))
    });
    assert_eq!(link.write_attempt_count(), 1);
    w.update(|_, cx| {
        assert!(
            app.read(cx)
                .term()
                .unwrap()
                .vt
                .snapshot()
                .plain_text()
                .contains("PROVIDER-FIRST")
        )
    });
    {
        let r = fixture.requests.lock().unwrap();
        assert_eq!(r.len(), 2);
        assert_eq!(r[0].authorization, format!("Bearer {PUBLIC_TOKEN}"));
        assert_eq!(r[0].path, "/v1/chat/completions");
        assert_eq!(r[0].body["model"], "public-tools");
        assert_eq!(r[0].body["stream"], true);
        assert_eq!(
            r[0].body["tools"][0]["function"]["name"],
            "omni_terminal_exec"
        );
        assert!(
            r[1].body["messages"]
                .as_array()
                .unwrap()
                .iter()
                .any(|m| m["role"] == "tool"
                    && m["content"].as_str().unwrap().contains("PROVIDER-FIRST"))
        );
        assert!(!r[0].body.to_string().contains(PUBLIC_TOKEN));
    }
    click(&mut w, "ai-cancel");
    wait_provider(&mut w, &app, |a| a.term().unwrap().pending.is_none());
    std::thread::sleep(std::time::Duration::from_millis(180));
    w.run_until_parked();
    assert_eq!(link.write_attempt_count(), 1);
    assert_eq!(
        fixture.requests.lock().unwrap().len(),
        2,
        "second cancellation must not send third provider request"
    );
    open_provider_ui(&mut w, &app);
    click(&mut w, "provider-clear-key");
    click(&mut w, "provider-cancel");
    w.update(|_, cx| assert!(app.read(cx).provider_settings.credential.is_some()));
    open_provider_ui(&mut w, &app);
    click(&mut w, "provider-clear-key");
    click(&mut w, "provider-save");
    w.update(|_, cx| assert!(app.read(cx).provider_settings.credential.is_none()));
    type_commandbar(&mut w, "# 无key不应发网络");
    w.simulate_keystrokes("enter");
    w.run_until_parked();
    assert_eq!(fixture.requests.lock().unwrap().len(), 2);
    w.update(|_, cx| app.update(cx, |a, cx| a.shutdown_sessions(cx)));
    let (mut restart, reopened, _) = open(cx, &rt, dir.path());
    restart.update(|_, cx| {
        let a = reopened.read(cx);
        assert_eq!(a.provider_settings.applied.endpoint, fixture.endpoint);
        assert_eq!(a.provider_settings.applied.model, "public-tools");
        assert!(a.provider_settings.credential.is_none());
    });
    restart.update(|_, cx| reopened.update(cx, |a, cx| a.shutdown_sessions(cx)));
}

#[gpui::test]
fn provider_actual_ui_http_errors_cancel_late_tabs_generation_and_close_unapproved(
    cx: &mut gpui::TestAppContext,
) {
    use omnipanel_app_core::ai::protocol_fixture::{PUBLIC_TOKEN, ProtocolFixture};
    let rt = runtime();
    let fixture = rt.block_on(ProtocolFixture::spawn()).unwrap();
    let dir = tempfile::tempdir().unwrap();
    let (mut w, app, first_link) = open(cx, &rt, dir.path());
    external_mode(&mut w, &app);
    let _ = captured(&rt, &first_link);
    let first = w.update(|_, cx| app.read(cx).active_id().unwrap());
    w.update(|_, cx| app.update(cx, |a, cx| a.start_pump(first, cx)));
    for (model, error) in [
        ("public-401", "401"),
        ("public-drop", "断流"),
        ("public-timeout", "超时"),
    ] {
        open_provider_ui(&mut w, &app);
        settings_field(&mut w, "provider-endpoint", &fixture.endpoint);
        settings_field(&mut w, "provider-model", model);
        settings_field(&mut w, "provider-timeout", "1");
        settings_field(&mut w, "provider-key", PUBLIC_TOKEN);
        click(&mut w, "provider-save");
        let before = fixture.requests.lock().unwrap().len();
        type_commandbar(&mut w, "# 本地协议错误验证");
        w.simulate_keystrokes("enter");
        wait_provider(&mut w, &app, |a| {
            a.term().unwrap().work_status == omnipanel_app_core::ai::WorkStatus::Failed
        });
        w.update(|_, cx| {
            let a = app.read(cx);
            let e = a.term().unwrap().ai_notice.as_deref().unwrap_or("");
            assert!(e.contains(error), "expected {error}, got {e}");
            assert!(!e.contains(PUBLIC_TOKEN));
            assert!(a.term().unwrap().pending.is_none());
        });
        assert_eq!(fixture.requests.lock().unwrap().len(), before + 1);
        assert_eq!(first_link.write_attempt_count(), 0);
    }
    open_provider_ui(&mut w, &app);
    settings_field(&mut w, "provider-model", "public-late");
    click(&mut w, "provider-save");
    type_commandbar(&mut w, "# 本地协议延迟回复");
    w.simulate_keystrokes("enter");
    let (second_link, initial) = isolated_link(&rt, dir.path(), "public-second-home");
    let second = w.update(|window, cx| {
        app.update(cx, |a, cx| {
            let id = a
                .workspace
                .open_terminal(omnipanel_app_core::LOCAL_SHELL_ID, "PUBLIC second");
            let mut s = crate::terminal_session::TerminalSession::new(
                omnipanel_app_core::LOCAL_SHELL_ID,
                100,
                28,
            );
            s.ssh = Some(second_link.clone());
            s.vt.advance(&initial);
            s.prompt
                .on_pty_bytes(&initial, &s.vt.snapshot().plain_text(), false);
            s.input_mode = omnipanel_app_core::ai::TerminalInputMode::External;
            a.sessions.insert(id, s);
            a.select_tab(id, window, cx);
            a.start_pump(id, cx);
            id
        })
    });
    type_commandbar(&mut w, "PUBLIC SECOND UNSENT");
    wait_provider(&mut w, &app, |a| {
        a.sessions[&first].ai_stream.contains("PUBLIC流式片段乙")
    });
    w.update(|_, cx| {
        let a = app.read(cx);
        assert_eq!(a.active_id(), Some(second));
        assert!(a.sessions[&second].ai_stream.is_empty());
        assert_eq!(a.command_input.read(cx).value(), "PUBLIC SECOND UNSENT");
    });
    assert_eq!(second_link.write_attempt_count(), 0);
    type_commandbar(&mut w, "# 请求后断开generation");
    w.simulate_keystrokes("enter");
    let old_generation = w.update(|_, cx| app.read(cx).sessions[&second].generation);
    click(&mut w, "terminal-link");
    std::thread::sleep(Duration::from_millis(450));
    let executor = w.update(|_, cx| cx.background_executor().clone());
    executor.advance_clock(Duration::from_millis(100));
    w.run_until_parked();
    draw(&mut w);
    w.update(|_, cx| {
        let a = app.read(cx);
        assert!(a.sessions[&second].generation > old_generation);
        assert!(a.sessions[&second].ai_stream.is_empty());
        assert!(a.sessions[&second].pending.is_none());
    });
    assert_eq!(second_link.write_attempt_count(), 0);
    w.update(|window, cx| app.update(cx, |a, cx| a.select_tab(first, window, cx)));
    open_provider_ui(&mut w, &app);
    settings_field(&mut w, "provider-model", "public-tools");
    click(&mut w, "provider-save");
    type_commandbar(&mut w, "# 关闭未批准工具");
    w.simulate_keystrokes("enter");
    wait_provider(&mut w, &app, |a| a.term().unwrap().pending.is_some());
    w.update(|window, cx| app.update(cx, |a, cx| a.close_tab(first, window, cx)));
    std::thread::sleep(Duration::from_millis(100));
    w.run_until_parked();
    assert_eq!(first_link.write_attempt_count(), 0);
    let root = dir.path().join("native-data");
    for entry in std::fs::read_dir(root).unwrap() {
        let p = entry.unwrap().path();
        if p.is_file() {
            let bytes = std::fs::read(p).unwrap();
            assert!(
                !bytes
                    .windows(PUBLIC_TOKEN.len())
                    .any(|v| v == PUBLIC_TOKEN.as_bytes()),
                "key cannot reach settings/history/SQLite"
            );
        }
    }
    w.update(|_, cx| app.update(cx, |a, cx| a.shutdown_sessions(cx)));
}

/// Repeat settings entry with real focus in PTY, command input and history.
/// This is a discoverability fallback, not proof that manual menu failure was
/// an application bug. Repeated shortcut must not reset an open draft.
#[gpui::test]
fn settings_shortcut_reopens_after_history_and_cancel(_cx: &mut gpui::TestAppContext) {
    let mut cx = real_font_context();
    let rt = runtime();
    let dir = tempfile::tempdir().unwrap();
    let (mut window, app, link) = open(&mut cx, &rt, dir.path());
    let _ = captured(&rt, &link);
    let path = dir.path().join("native-data/terminal-settings.json");
    for external in [false, true] {
        if external { external_mode(&mut window, &app); }
        for from_history in [false, true] {
            if from_history {
                window.simulate_keystrokes("ctrl-r");
                draw(&mut window);
                window.update(|_, cx| assert!(app.read(cx).history.open));
            }
            window.simulate_keystrokes("ctrl-,");
            draw(&mut window);
            window.update(|_, cx| {
                assert!(app.read(cx).settings.open);
                assert!(!app.read(cx).history.open);
                assert!(!app.read(cx).toolbar_menu_open);
            });
            click(&mut window, "settings-history-persist-off");
            window.simulate_keystrokes("ctrl-,");
            window.update(|_, cx| assert!(!app.read(cx).settings.history_persist));
            window.simulate_keystrokes("escape");
            draw(&mut window);
            window.update(|_, cx| {
                assert!(!app.read(cx).settings.open);
                assert!(app.read(cx).settings.history_persist);
                assert!(app.read(cx).settings.applied.history_persist);
            });
            assert!(!path.exists(), "shortcut/Escape must not write settings");
        }
    }
    // An existing settings file must not be rewritten by subsequent opens.
    window.simulate_keystrokes("ctrl-,");
    draw(&mut window);
    click(&mut window, "settings-history-persist-off");
    click(&mut window, "settings-save");
    let saved = settings_file_stamp(&path);
    window.simulate_keystrokes("ctrl-r escape ctrl-,");
    draw(&mut window);
    click(&mut window, "settings-history-persist-on");
    click(&mut window, "settings-cancel");
    assert_eq!(settings_file_stamp(&path), saved);
    window.update(|_, cx| assert!(!app.read(cx).settings.applied.history_persist));
    window.update(|_, cx| app.update(cx, |a, cx| a.shutdown_sessions(cx)));
}

/// OS-side window removal need not pass through our titlebar or veto hook.
/// A retained entity must still release the local PTY/session links.
#[gpui::test]
fn native_window_removed_cleans_sessions_without_titlebar(_cx: &mut gpui::TestAppContext) {
    let mut cx = real_font_context();
    let rt = runtime();
    let dir = tempfile::tempdir().unwrap();
    let (mut window, app, link) = open(&mut cx, &rt, dir.path());
    let _ = captured(&rt, &link);
    window.update(|w, _| w.remove_window());
    cx.run_until_parked();
    cx.update(|cx| {
        let a = app.read(cx);
        assert!(a.sessions.is_empty(), "closed window retained terminal sessions");
    });
}

/// Test-platform reopen only, not a claim of desktop/X11 restart acceptance.
#[gpui::test]
fn window_removed_reopen_same_data_restores_off_off_and_no_d_append(_cx: &mut gpui::TestAppContext) {
    let mut cx = real_font_context();
    let rt = runtime();
    let dir = tempfile::tempdir().unwrap();
    let (mut window, app, link) = open(&mut cx, &rt, dir.path());
    let _ = captured(&rt, &link);
    external_mode(&mut window, &app);
    type_commandbar(&mut window, "echo REOPEN-A");
    window.simulate_keystrokes("enter");
    sync_pty(&mut window, &app, &rt, &link);
    window.simulate_keystrokes("ctrl-,");
    draw(&mut window);
    click(&mut window, "settings-history-persist-off");
    click(&mut window, "settings-copy-on-select-off");
    click(&mut window, "settings-save");
    window.update(|w, _| w.remove_window());
    cx.run_until_parked();
    cx.update(|cx| assert!(app.read(cx).sessions.is_empty()));

    let (mut window2, app2, link2) = open(&mut cx, &rt, dir.path());
    let _ = captured(&rt, &link2);
    window2.update(|_, cx| {
        let a = app2.read(cx);
        assert!(!a.settings.applied.copy_on_select);
        assert!(!a.settings.applied.history_persist);
    });
    external_mode(&mut window2, &app2);
    type_commandbar(&mut window2, "echo REOPEN-D");
    window2.simulate_keystrokes("enter");
    sync_pty(&mut window2, &app2, &rt, &link2);
    window2.update(|_, cx| {
        let a = app2.read(cx);
        let rows = a.history.store.as_ref().unwrap()
            .terminal_history_load_session(&a.term().unwrap().history_session_id).unwrap();
        assert_eq!(rows.len(), 1, "off must not append after reopen: {rows:?}");
        assert!(rows[0].command.contains("REOPEN-A"));
        assert!(!rows.iter().any(|r| r.command.contains("REOPEN-D")));
    });
    window2.update(|w, _| w.remove_window());
    cx.run_until_parked();
    cx.update(|cx| assert!(app2.read(cx).sessions.is_empty()));
}


// Dispatch actual key-down events to the production terminal view. This is
// TestPlatform input, not OS physical input and not start_ai/commandbar_submit.
fn passthrough_key_events(w: &mut gpui::VisualTestContext, text: &str) {
    for ch in text.chars() {
        let key = if ch == ' ' { "space".to_string() } else { ch.to_string() };
        let keystroke = gpui::Keystroke { modifiers: Modifiers::default(), key, key_char: Some(ch.to_string()) };
        w.simulate_event(gpui::KeyDownEvent {
            keystroke: keystroke.clone(),
            is_held: false,
            prefer_character_input: false,
        });
        w.simulate_event(gpui::KeyUpEvent { keystroke });
    }
    let keystroke = gpui::Keystroke::parse("enter").unwrap();
    w.simulate_event(gpui::KeyDownEvent {
        keystroke: keystroke.clone(), is_held: false, prefer_character_input: false,
    });
    w.simulate_event(gpui::KeyUpEvent { keystroke });
    draw(w);
}

// Text from real StyledText layouts registered during render/prepaint, clipped
// to the current document viewport. Not ai_stream or timeline string assertions.
fn painted_document_text(w: &mut gpui::VisualTestContext, app: &Entity<NativeApp>) -> String {
    draw(w);
    w.update(|_, cx| {
        let selection = app.read(cx).term().unwrap().document.selection.borrow();
        let viewport = selection.viewport.expect("real document viewport");
        selection.rich.values().filter(|layout| {
            let b = layout.bounds();
            b.size.width > px(0.) && b.size.height > px(0.)
                && b.bottom() > viewport.top() && b.top() < viewport.bottom()
                && b.right() > viewport.left() && b.left() < viewport.right()
        }).map(|layout| layout.text()).collect::<Vec<_>>().join("\n")
    })
}

#[gpui::test]
fn inline_body_real_render_pure_stream_error_stop_and_tool_reply(cx: &mut gpui::TestAppContext) {
    use omnipanel_app_core::ai::{AiEvent, WorkStatus};
    let rt = runtime();
    let dir = tempfile::tempdir().unwrap();
    let (mut w, app, _) = open(cx, &rt, dir.path());
    passthrough_key_events(&mut w, "how does this work");
    w.update(|_, cx| app.update(cx, |a, cx| {
        let id = a.active_id().unwrap();
        assert_eq!(a.term().unwrap().ai_timeline.len(), 1, "actual key-down Enter must route NL");
        a.term_mut().unwrap().current_turn_mut().unwrap().notice = None;
        a.apply_one_ai_event(id, AiEvent::Thinking { text: "PUBLIC thinking".into() });
        a.apply_one_ai_event(id, AiEvent::TextDelta { text: "BODY-FIRST🙂".into() });
        cx.notify();
    }));
    let text = painted_document_text(&mut w, &app);
    assert_eq!(text.matches("BODY-FIRST🙂").count(), 1, "body must be rendered by default, not just received: {text}");
    w.update(|_, cx| app.update(cx, |a, cx| {
        let id = a.active_id().unwrap();
        a.apply_one_ai_event(id, AiEvent::TextDelta { text: " BODY-SECOND".into() });
        cx.notify();
    }));
    let text = painted_document_text(&mut w, &app);
    assert_eq!(text.matches("BODY-FIRST🙂 BODY-SECOND").count(), 1);
    // Split at the tool boundary: preface remains above the command; later
    // reply must appear after its real PTY block without expanding details.
    w.update(|_, cx| app.update(cx, |a, cx| {
        let id = a.active_id().unwrap();
        let s = a.term_mut().unwrap();
        s.current_turn_mut().unwrap().on_proposed("echo PUBLIC-RENDER");
        s.current_turn_mut().unwrap().on_approved();
        a.apply_one_ai_event(id, AiEvent::TextDelta { text: "AFTER-TOOL-VISIBLE".into() });
        a.term_mut().unwrap().work_status = WorkStatus::Done;
        cx.notify();
    }));
    let text = painted_document_text(&mut w, &app);
    assert_eq!(text.matches("BODY-FIRST🙂 BODY-SECOND").count(), 1, "preface must not duplicate");
    assert_eq!(text.matches("AFTER-TOOL-VISIBLE").count(), 1, "post-tool reply must be visible without details: {text}");
    assert!(w.debug_bounds("execution-result-details").is_none());
    w.update(|_, cx| app.update(cx, |a, cx| {
        let id = a.active_id().unwrap();
        a.apply_one_ai_event(id, AiEvent::Failed { message: "PUBLIC transport interrupted".into(), session_id: format!("{id}") });
        cx.notify();
    }));
    let text = painted_document_text(&mut w, &app);
    assert!(text.contains("PUBLIC transport interrupted"));
    assert!(text.contains("AFTER-TOOL-VISIBLE"));
    w.update(|_, cx| app.update(cx, |a, cx| { let id=a.active_id().unwrap();a.cancel_ai(id,cx); }));
    let text = painted_document_text(&mut w, &app);
    assert!(text.contains("AFTER-TOOL-VISIBLE"), "stop preserves already rendered reply");
    w.update(|_, cx| app.update(cx, |a, cx| a.shutdown_sessions(cx)));
}

#[gpui::test]
fn passthrough_actual_keys_http_inline_approve_pty_followup_second_cancel(cx: &mut gpui::TestAppContext) {
    use omnipanel_app_core::ai::{configured::ProviderConfig, protocol_fixture::{ProtocolFixture, PUBLIC_TOKEN}};
    let rt=runtime();
    let fixture=rt.block_on(ProtocolFixture::spawn()).unwrap();
    let dir=tempfile::tempdir().unwrap();
    let (mut w,app,link)=open(cx,&rt,dir.path());
    w.update(|_,cx|app.update(cx,|a,cx|{
        a.provider_settings.applied=ProviderConfig{endpoint:fixture.endpoint.clone(),model:"public-text".into(),timeout_seconds:10,..Default::default()};
        a.provider_settings.credential=Some(PUBLIC_TOKEN.into());
        let id=a.active_id().unwrap();a.start_pump(id,cx);
    }));
    passthrough_key_events(&mut w,"how does this work");
    wait_provider(&mut w,&app,|a|a.term().unwrap().work_status==omnipanel_app_core::ai::WorkStatus::Done);
    let text=painted_document_text(&mut w,&app);
    assert!(text.contains("PUBLIC真实HTTP片段甲🙂"),"pure HTTP answer must be visibly rendered: {text}");
    assert!(text.contains("PUBLIC流式片段乙"));
    assert_eq!(fixture.requests.lock().unwrap().len(),1);
    w.update(|_,cx|app.update(cx,|a,_|a.provider_settings.applied.model="public-tools".into()));
    passthrough_key_events(&mut w,"please inspect this output");
    wait_provider(&mut w,&app,|a|a.term().unwrap().pending.is_some());
    let before_approval=link.write_attempt_count();
    click(&mut w,"ai-approve");
    wait_provider(&mut w,&app,|a|a.term().unwrap().pending.as_ref().is_some_and(|p|p.command.contains("SECOND")));
    assert_eq!(link.write_attempt_count(),before_approval+1,"only actual approved command adds one PTY write");
    {
        let requests=fixture.requests.lock().unwrap();
        assert_eq!(requests.len(),3);
        let tools=requests[2].body["messages"].as_array().unwrap().iter().filter(|m|m["role"]=="tool").collect::<Vec<_>>();
        assert_eq!(tools.len(),1);
        let result=tools[0]["content"].as_str().unwrap();
        assert!(result.contains("exit_code: 0") && result.lines().any(|l|l.trim()=="PROVIDER-FIRST"),"real completed output required: {result}");
        assert!(!result.contains("TIMEOUT") && !result.contains("超时"));
    }
    let text=painted_document_text(&mut w,&app);
    assert!(text.contains("PUBLIC-ROUND-1"),"tool-followup from second HTTP request must be visible without details: {text}");
    assert_eq!(text.matches("PUBLIC-ROUND-1").count(),1,"streamed followup not duplicated");
    assert!(w.debug_bounds("execution-result-details").is_none());
    w.update(|_,cx|{
        let a=app.read(cx);let s=a.term().unwrap();
        assert!(s.vt.snapshot().plain_text().contains("PROVIDER-FIRST"));
        assert!(!s.vt.snapshot().plain_text().contains("PROVIDER-SECOND"));
    });
    w.update(|_,cx|{
        let a=app.read(cx);let s=a.term().unwrap();
        assert_eq!(s.prompt.last_exit_code,Some(0),"actual OSC133D exit");
        assert!(s.vt.snapshot().plain_text().lines().any(|l|l.trim()=="PROVIDER-FIRST"),"unique output not echo");
        let rows=a.history.store.as_ref().unwrap().terminal_history_load_session(&s.history_session_id).unwrap();
        let first=rows.iter().find(|r|r.command.contains("FIRST")).unwrap();
        assert_eq!(first.status,"completed");assert_eq!(first.exit_code,Some(0));assert!(first.completed_at.is_some());
    });
    click(&mut w,"ai-cancel");
    wait_provider(&mut w,&app,|a|a.term().unwrap().pending.is_none());
    assert_eq!(link.write_attempt_count(),before_approval+1,"second cancel must not write command");
    assert_eq!(fixture.requests.lock().unwrap().len(),3,"no extra request after unapproved cancel");
    w.update(|_,cx|app.update(cx,|a,cx|a.shutdown_sessions(cx)));
}


#[gpui::test]
fn inline_body_real_render_long_pending_and_two_tab_isolation(cx: &mut gpui::TestAppContext) {
    use omnipanel_app_core::{ai::{AiEvent, PendingCommand, WorkStatus}, AiTimelineTurn};
    let rt=runtime();let dir=tempfile::tempdir().unwrap();
    let (mut w,app,_)=open(cx,&rt,dir.path());
    passthrough_key_events(&mut w,"how does this work");
    let first=w.update(|_,cx|app.read(cx).active_id().unwrap());
    w.update(|_,cx|app.update(cx,|a,cx|{
        a.term_mut().unwrap().current_turn_mut().unwrap().notice=None;
        let long=format!("LONG-START\n{}LONG-TAIL", "公开流式长回答\n".repeat(120));
        a.apply_one_ai_event(first,AiEvent::TextDelta{text:long});
        a.apply_one_ai_event(first,AiEvent::CommandProposed(PendingCommand{
            session_id:format!("{first}"),command:"echo PUBLIC-LONG".into(),summary:String::new(),
            target_label:"synthetic local".into(),dangerous:false,auto_execute:false,
            confirm_label:"同意并执行".into(),second_confirm_label:None,
        }));
        cx.notify();
    }));
    draw(&mut w);
    let approve=w.debug_bounds("ai-approve").expect("long reply keeps approval button rendered");
    w.update(|_,cx|{
        let a=app.read(cx);let viewport=a.term().unwrap().document.selection.borrow().viewport.unwrap();
        assert!(approve.top()>=viewport.top()&&approve.bottom()<=viewport.bottom(),"long text must not push approval outside viewport: {approve:?} {viewport:?}");
    });
    let (second_link,initial)=isolated_link(&rt,dir.path(),"second-render-home");
    let second=w.update(|window,cx|app.update(cx,|a,cx|{
        let id=a.workspace.open_terminal(omnipanel_app_core::LOCAL_SHELL_ID,"PUBLIC second");
        let mut s=crate::terminal_session::TerminalSession::new(omnipanel_app_core::LOCAL_SHELL_ID,100,28);
        s.ssh=Some(second_link.clone());s.vt.advance(&initial);
        s.prompt.on_pty_bytes(&initial,&s.vt.snapshot().plain_text(),false);
        let mut turn=AiTimelineTurn::start("second synthetic turn");turn.on_followup_delta("SECOND-TAB-VISIBLE");
        s.document.begin_ai(&s.vt.document_snapshot(),0);s.ai_timeline.push(turn);s.work_status=WorkStatus::Done;
        a.sessions.insert(id,s);a.select_tab(id,window,cx);id
    }));
    let text=painted_document_text(&mut w,&app);
    assert!(text.contains("SECOND-TAB-VISIBLE"));assert!(!text.contains("LONG-TAIL"));
    w.update(|_,cx|app.update(cx,|a,cx|{
        a.apply_one_ai_event(first,AiEvent::TextDelta{text:"FIRST-TAB-LATE".into()});
        assert_eq!(a.active_id(),Some(second));cx.notify();
    }));
    let text=painted_document_text(&mut w,&app);
    assert!(text.contains("SECOND-TAB-VISIBLE"));assert!(!text.contains("FIRST-TAB-LATE"));
    assert!(w.debug_bounds("ai-approve").is_none(),"other tab's pending action is not shown");
    w.update(|_,cx|app.update(cx,|a,cx|a.shutdown_sessions(cx)));
}
