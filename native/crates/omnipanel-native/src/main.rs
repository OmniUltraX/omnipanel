mod app;
mod appearance;
mod icons;
mod input_audit;
mod modules;
mod paste_route;
mod scale;
mod shell;
mod slice;
mod table_delegate;
mod theme;
mod titlebar;
mod window_layout;
mod window_material;
mod window_zoom;
// 终端视图/文档/选区/按键编码/展示投影已迁入 `omnipanel-mod-terminal`；
// 这里用别名把旧 `crate::terminal_view` 等路径接到模块 crate。
use omnipanel_mod_terminal::{
    controls as terminal_controls, document as terminal_document, keys,
    presentation as terminal_presentation, selection as document_selection,
    session as terminal_session, toolbar as terminal_toolbar, typography as terminal_typography,
    view as terminal_view, workspace_status,
};
#[cfg(all(test, unix))]
#[path = "../../patches/gpui-pre-linux-0.3.12/src/linux/x11/minimum_hint.rs"]
mod x11_minimum_hint_regression;

use omnipanel_app_core::serde_json;
use std::process::ExitCode;

use omnipanel_app_core::{NativePaths, run_headless_self_test};

use crate::slice::{BASELINE, SLICE_DATE, SLICE_ID};

fn main() -> ExitCode {
    let mut args = std::env::args().skip(1);
    match args.next().as_deref() {
        Some("-h") | Some("--help") => {
            print_help();
            ExitCode::SUCCESS
        }
        Some("--self-test") => run_self_test(false),
        Some("--check-real-sessions") => run_self_test(true),
        Some("--self-test-provider") => {
            let parent = if std::env::var_os("OMNIPANEL_NATIVE_HOME").is_some() {
                NativePaths::from_env().root
            } else {
                std::env::temp_dir()
            };
            let root = parent.join(omnipanel_app_core::terminal_history::unique_filename_id(
                "provider-check",
            ));
            let rt = tokio::runtime::Runtime::new().expect("provider check runtime");
            match rt.block_on(
                omnipanel_app_core::ai::provider_checks::exercise_provider(NativePaths::new(
                    root,
                )),
            ) {
                Ok(report) => {
                    println!("{report}");
                    ExitCode::SUCCESS
                }
                Err(error) => {
                    // This command generates its own loopback endpoint and public
                    // fixture token; no normal provider/key is read here.
                    eprintln!("Provider protocol check failed: {error:#}");
                    ExitCode::from(1)
                }
            }
        }
        Some("--serve-provider-protocol") => {
            let rt = tokio::runtime::Runtime::new().expect("isolated protocol runtime");
            rt.block_on(async {
                let fixture=omnipanel_app_core::ai::protocol_fixture::ProtocolFixture::spawn().await.expect("loopback bind");
                println!("SYNTHETIC LOOPBACK PROTOCOL SERVICE, NOT AI; endpoint={}",fixture.endpoint);
                let trace=std::env::var_os("OMNIPANEL_NATIVE_PROTOCOL_TRACE").filter(|v|v=="1").and_then(|_|std::env::var_os("OMNIPANEL_NATIVE_HOME")).map(std::path::PathBuf::from).filter(|p|p.is_absolute());
                if let Some(root)=&trace {std::fs::create_dir_all(root).expect("isolated public trace dir");}
                loop {
                    tokio::select! {
                        _=tokio::signal::ctrl_c()=>break,
                        _=tokio::time::sleep(std::time::Duration::from_millis(100))=>{
                            if let Some(root)=&trace {
                                let records=fixture.requests.lock().unwrap();
                                let safe=records.iter().filter(|r|r.authorization==format!("Bearer {}",omnipanel_app_core::ai::protocol_fixture::PUBLIC_TOKEN)).map(|r|serde_json::json!({"path":r.path,"body":r.body})).collect::<Vec<_>>();
                                let _=std::fs::write(root.join("public-http-trace.json"),serde_json::to_vec_pretty(&safe).unwrap());
                            }
                        }
                    }
                }
            });
            ExitCode::SUCCESS
        }
        Some("--self-test-settings") => {
            let parent = if std::env::var_os("OMNIPANEL_NATIVE_HOME").is_some() {
                NativePaths::from_env().root
            } else {
                std::env::temp_dir()
            };
            let root = parent.join(omnipanel_app_core::terminal_history::unique_filename_id(
                "settings-check",
            ));
            match omnipanel_app_core::terminal_settings_checks::exercise_settings(
                NativePaths::new(root),
            ) {
                Ok(report) => {
                    println!("{report}");
                    ExitCode::SUCCESS
                }
                Err(error) => {
                    eprintln!("settings selftest failed: {error:#}");
                    ExitCode::from(1)
                }
            }
        }
        Some("--self-test-completion") => {
            let parent = if std::env::var_os("OMNIPANEL_NATIVE_HOME").is_some() {
                NativePaths::from_env().root
            } else {
                std::env::temp_dir()
            };
            let root = parent.join(omnipanel_app_core::terminal_history::unique_filename_id(
                "completion-check",
            ));
            let result = tokio::runtime::Runtime::new()
                .map_err(anyhow::Error::from)
                .and_then(|rt| {
                    rt.block_on(
                        omnipanel_app_core::terminal_completion_checks::exercise_completion(
                            NativePaths::new(root),
                        ),
                    )
                });
            match result {
                Ok(report) => {
                    println!("{report}");
                    ExitCode::SUCCESS
                }
                Err(error) => {
                    eprintln!("completion selftest failed: {error:#}");
                    ExitCode::from(1)
                }
            }
        }
        Some("--self-test-commandbar") => {
            let parent = if std::env::var_os("OMNIPANEL_NATIVE_HOME").is_some() {
                NativePaths::from_env().root
            } else {
                std::env::temp_dir()
            };
            let root = parent.join(omnipanel_app_core::terminal_history::unique_filename_id(
                "commandbar-check",
            ));
            let result = tokio::runtime::Runtime::new()
                .map_err(anyhow::Error::from)
                .and_then(|rt| {
                    rt.block_on(
                        omnipanel_app_core::terminal_commandbar_checks::exercise_commandbar(
                            NativePaths::new(root),
                        ),
                    )
                });
            match result {
                Ok(report) => {
                    println!("{report}");
                    ExitCode::SUCCESS
                }
                Err(error) => {
                    eprintln!("commandbar selftest failed: {error:#}");
                    ExitCode::from(1)
                }
            }
        }
        Some("--self-test-search") => {
            let parent = if std::env::var_os("OMNIPANEL_NATIVE_HOME").is_some() {
                NativePaths::from_env().root
            } else {
                std::env::temp_dir()
            };
            let root = parent.join(format!("search-check-{}", std::process::id()));
            let result=tokio::runtime::Builder::new_multi_thread().worker_threads(2).enable_all().build().map_err(anyhow::Error::from).and_then(|rt|rt.block_on(omnipanel_app_core::terminal_search_checks::exercise_terminal_feed_search(NativePaths::new(root))));
            match result {
                Ok(report) => {
                    println!("{report}");
                    ExitCode::SUCCESS
                }
                Err(error) => {
                    eprintln!("search selftest failed: {error:#}");
                    ExitCode::from(1)
                }
            }
        }
        Some("--self-test-history") => {
            let parent = if std::env::var_os("OMNIPANEL_NATIVE_HOME").is_some() {
                NativePaths::from_env().root
            } else {
                std::env::temp_dir()
            };
            let root = parent.join(omnipanel_app_core::terminal_history::unique_filename_id(
                "history-check",
            ));
            let result = tokio::runtime::Builder::new_multi_thread()
                .worker_threads(2)
                .enable_all()
                .build()
                .map_err(anyhow::Error::from)
                .and_then(|rt| {
                    rt.block_on(
                        omnipanel_app_core::terminal_history_checks::exercise_terminal_history(
                            NativePaths::new(root),
                        ),
                    )
                });
            match result {
                Ok(report) => {
                    println!("{report}");
                    ExitCode::SUCCESS
                }
                Err(error) => {
                    eprintln!("history selftest failed: {error:#}");
                    ExitCode::from(1)
                }
            }
        }
        Some("--self-test-sessions") => {
            let root = std::env::temp_dir().join(format!(
                "omnipanel-native-real-sessions-{}",
                std::process::id()
            ));
            let result = tokio::runtime::Runtime::new()
                .map_err(anyhow::Error::from)
                .and_then(|rt| {
                    rt.block_on(
                        omnipanel_app_core::real_session_checks::exercise_real_sessions(
                            omnipanel_app_core::NativePaths::new(root),
                        ),
                    )
                });
            match result {
                Ok(report) => {
                    println!("{report}");
                    ExitCode::SUCCESS
                }
                Err(error) => {
                    eprintln!("real-session selftest failed: {error:#}");
                    ExitCode::from(1)
                }
            }
        }
        Some(other) => {
            eprintln!("unknown argument: {other}");
            print_help();
            ExitCode::from(2)
        }
        None => match app::run_gui() {
            Ok(()) => ExitCode::SUCCESS,
            Err(err) => {
                eprintln!("failed to start native GUI: {err:#}");
                ExitCode::from(1)
            }
        },
    }
}

fn print_help() {
    println!(
        "OmniPanel Native (experimental, baseline official 0.8.70)\n\nDefault: real current-platform local shell PTY, nativehome only; model unconfigured.\nSaved SSH: explicit target/auth input + host-key confirmation/pinning; credentials are memory-only, no key-file discovery/keyring import.\nNo automatic cloud/model requests; only explicit configured AI submission; no silent mock fallback.\n\n--self-test-provider  Isolated synthetic loopback protocol test of real extracted OpenAI client, no external model\n--serve-provider-protocol  Explicit synthetic loopback HTTP/SSE server, NOT AI intelligence\n--self-test-settings  Native-only settings persistence/validation/reset + actual scoped metadata, no GUI\n--self-test-completion Scoped real cwd/path/saved-history + no-execution acceptance checks, no GUI\n--self-test-commandbar Isolated real Local/SSH commandbar submit/UTF8/exit/history checks, no GUI\n--self-test-search    Isolated real localPTY visible-document feed-search checks, no GUI\n--self-test-history   Isolated real localPTY + persistent terminal-history checks, no GUI\n--self-test-sessions  Isolated production localPTY + pinned SSH tests on temporary loopback servers, no GUI\n--self-test           Legacy isolated fixture/protocol regression, no GUI\n\nOMNIPANEL_NATIVE_TEST_MODE=1 explicitly starts the internal SSH/SQLite test fixtures.\nOMNIPANEL_NATIVE_AI_MOCK=1 explicitly selects labeled local simulated AI (not a real model).\nData: OMNIPANEL_NATIVE_HOME or ~/.omnipd-native, never ~/.omnipd by default.\nOMNIPANEL_NATIVE_ACCEPTANCE_SCRIPT under that HOME arms an isolated non-interactive driver; it is off unless both env vars are set. Not used in normal manual UI.\nLaunch with scripts/run-omnipanel-native.sh for this desktop scale1.5; no system setting changes.\nThis is partial terminal feature migration, not full parity or verified real-server/model/IME compatibility."
    );
}

fn run_self_test(real_sessions: bool) -> ExitCode {
    let paths = if std::env::var_os("OMNIPANEL_NATIVE_HOME").is_some() {
        NativePaths::from_env()
    } else {
        let dir =
            std::env::temp_dir().join(format!("omnipanel-native-self-test-{}", std::process::id()));
        NativePaths::new(dir)
    };
    let rt = match tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
    {
        Ok(rt) => rt,
        Err(err) => {
            eprintln!("runtime error: {err}");
            return ExitCode::from(1);
        }
    };
    let result = if real_sessions {
        rt.block_on(omnipanel_app_core::real_session_checks::exercise_real_sessions(paths))
    } else {
        rt.block_on(run_headless_self_test(paths))
    };
    match result {
        Ok(msg) => {
            println!("slice={SLICE_ID} date={SLICE_DATE} baseline={BASELINE}");
            println!("{msg}");
            ExitCode::SUCCESS
        }
        Err(err) => {
            eprintln!("self-test failed: {err:#}");
            ExitCode::from(1)
        }
    }
}
