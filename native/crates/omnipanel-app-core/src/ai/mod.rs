//! Terminal AI protocol aligned with official 0.8.58 names and confirm semantics.
//!
//! See `docs/TERMINAL-AI-MODES.md`. This crate does not silently invent other
//! mode names, and does not auto-execute generated commands.

pub mod http_fixture;
mod mock;
pub mod official_loop;
pub mod orchestrator;
mod propose;
mod provider;
mod routing;
pub mod sse;
mod types;

pub use mock::LabeledMockProvider;
pub use official_loop::{
    ApprovalSlot, OFFICIAL_CORE_GAPS, OFFICIAL_FIXTURE_LABEL, OfficialTurnEvents,
    exercise_official_http_orchestrator, exercise_official_multi_step, run_labeled_official_turn,
    spawn_gui_official_turn,
};
pub use orchestrator::{Orchestrator, SHELL_AGENT_GAPS, work_status_from_events};
pub use propose::{
    ApprovalOutcome, FIRST_DEFAULT_MULTI_STEP, HIGH_RISK_REVIEW_COMMAND, MULTI_STEP_HINT,
    MULTI_STEP_STANDALONE, SECOND_FIXTURE_COMMAND, command_from_prompt, is_harmless_command,
    is_high_risk_review_command, prompt_requests_multi_step, propose_from_prompt,
    resolve_approved_write, wants_multi_step_followup,
};
pub use provider::{AiProvider, AiProviderKind, OpenAiCompatibleAdapter, UnconfiguredProvider};
pub use routing::{
    DecideContext, PassthroughDecision, decide_passthrough_enter, is_known_shell_verb,
    should_route_input_to_ai,
};
pub use sse::{HTTP_FIXTURE_LABEL, HTTP_FIXTURE_MODEL};
pub use types::{
    AiError, AiEvent, ApprovalDecision, PendingCommand, ProviderStatus, ShellAgentPhase,
    StreamSession, TerminalInputMode, WorkStatus,
};

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;

    #[test]
    fn official_mode_ids_and_zh_labels() {
        assert_eq!(TerminalInputMode::Interactive.as_id(), "interactive");
        assert_eq!(TerminalInputMode::External.as_id(), "external");
        assert_eq!(TerminalInputMode::Interactive.zh_label(), "直通");
        assert_eq!(TerminalInputMode::External.zh_label(), "命令栏");
        assert_eq!(
            TerminalInputMode::from_id("interactive"),
            Some(TerminalInputMode::Interactive)
        );
        assert_eq!(
            TerminalInputMode::from_id("external"),
            Some(TerminalInputMode::External)
        );
        assert_eq!(TerminalInputMode::default(), TerminalInputMode::Interactive);
    }

    #[test]
    fn nl_routing_matches_official_examples() {
        assert!(should_route_input_to_ai("帮我看一下磁盘占用"));
        assert!(should_route_input_to_ai("查看当前有哪些进程？"));
        assert!(should_route_input_to_ai("what is using port 8080?"));
        assert!(!should_route_input_to_ai("ls -la"));
        assert!(!should_route_input_to_ai("git status"));
        assert!(!should_route_input_to_ai("ssh test@127.0.0.1"));
        assert!(!should_route_input_to_ai("# comment"));
        assert!(!should_route_input_to_ai(""));
    }

    #[test]
    fn passthrough_gates_and_approve_pending() {
        let mut ctx = DecideContext::default();
        ctx.passthrough_ai_enter_enabled = true;
        ctx.line_reliable = true;
        ctx.line = "帮我列出文件".into();
        assert!(matches!(
            decide_passthrough_enter(&ctx),
            PassthroughDecision::RouteAi { .. }
        ));

        ctx.alt_screen = true;
        assert_eq!(
            decide_passthrough_enter(&ctx),
            PassthroughDecision::Passthrough
        );

        ctx.alt_screen = false;
        ctx.command_running = true;
        assert_eq!(
            decide_passthrough_enter(&ctx),
            PassthroughDecision::Passthrough
        );

        ctx.command_running = false;
        ctx.line.clear();
        ctx.awaiting_approval = true;
        assert_eq!(
            decide_passthrough_enter(&ctx),
            PassthroughDecision::ApprovePending
        );

        ctx.awaiting_approval = false;
        ctx.passthrough_ai_enter_enabled = false;
        ctx.line = "帮我列出文件".into();
        assert_eq!(
            decide_passthrough_enter(&ctx),
            PassthroughDecision::Passthrough
        );
    }

    #[test]
    fn passthrough_does_not_route_nl_while_command_or_tui_runs() {
        let mut ctx = DecideContext::default();
        ctx.passthrough_ai_enter_enabled = true;
        ctx.line_reliable = true;
        ctx.line = "帮我列出文件".into();
        ctx.command_running = true;
        assert_eq!(
            decide_passthrough_enter(&ctx),
            PassthroughDecision::Passthrough
        );
        ctx.command_running = false;
        ctx.alt_screen = true;
        assert_eq!(
            decide_passthrough_enter(&ctx),
            PassthroughDecision::Passthrough
        );
        // Official: empty Enter on the confirm card still approves even if a
        // stale commandRunning flag is set, but not during a TUI/alt-screen.
        ctx.alt_screen = false;
        ctx.command_running = true;
        ctx.line.clear();
        ctx.awaiting_approval = true;
        assert_eq!(
            decide_passthrough_enter(&ctx),
            PassthroughDecision::ApprovePending
        );
        ctx.alt_screen = true;
        assert_eq!(
            decide_passthrough_enter(&ctx),
            PassthroughDecision::Passthrough
        );
    }

    #[tokio::test]
    async fn unconfigured_provider_does_not_invent_answers() {
        let p = UnconfiguredProvider;
        assert_eq!(p.status(), ProviderStatus::Unconfigured);
        let err = p
            .start(StreamSession::new("s1", "帮我写一条 ls"))
            .await
            .unwrap_err();
        match err {
            AiError::Unconfigured { message } => {
                assert!(message.contains("未配置"));
            }
            other => panic!("unexpected {other:?}"),
        }
    }

    #[tokio::test]
    async fn labeled_mock_streams_and_never_auto_executes() {
        let p = LabeledMockProvider::new();
        assert!(p.status().is_labeled_mock());
        let evs = p
            .collect_all(StreamSession::new("s-mock", "帮我列出当前目录").labeled_mock())
            .await
            .unwrap();
        assert!(
            evs.iter()
                .any(|e| matches!(e, AiEvent::Notice { text } if text.contains("本地 mock"))),
            "mock stream must be labeled, got {evs:?}"
        );
        let pending = evs.iter().find_map(|e| match e {
            AiEvent::CommandProposed(cmd) => Some(cmd.clone()),
            _ => None,
        });
        let cmd = pending.expect("mock should propose a command for review");
        assert!(!cmd.auto_execute, "proposed command must not auto-execute");
        assert_eq!(cmd.command, "ls -la");
        assert_eq!(cmd.confirm_label, "同意并执行");
        assert!(evs.iter().any(|e| matches!(e, AiEvent::Done { .. })));
    }

    #[tokio::test]
    async fn mock_cancel_stops_stream() {
        let p = Arc::new(LabeledMockProvider::slow());
        let p2 = p.clone();
        let handle = tokio::spawn(async move {
            p2.collect_all(StreamSession::new("s-cancel", "慢请求").labeled_mock())
                .await
        });
        // Give the stream a moment, then cancel.
        tokio::time::sleep(std::time::Duration::from_millis(20)).await;
        p.cancel("s-cancel");
        let evs = handle.await.unwrap().unwrap();
        assert!(
            evs.iter().any(
                |e| matches!(e, AiEvent::Cancelled { session_id } if session_id == "s-cancel")
            )
        );
    }

    #[test]
    fn approval_is_explicit() {
        let pending = PendingCommand {
            session_id: "s".into(),
            command: "ls -la".into(),
            summary: "列出目录".into(),
            target_label: "本地 SSH 夹具 · 测试会话 s".into(),
            dangerous: false,
            auto_execute: false,
            confirm_label: "同意并执行".into(),
            second_confirm_label: None,
        };
        assert_eq!(
            pending.decide(ApprovalDecision::Approve),
            Some("ls -la".into())
        );
        let danger = PendingCommand {
            dangerous: true,
            second_confirm_label: Some("确认执行".into()),
            auto_execute: false,
            ..pending.clone()
        };
        assert_eq!(danger.decide(ApprovalDecision::Approve), None);
        assert_eq!(
            danger.decide(ApprovalDecision::ConfirmDanger),
            Some("ls -la".into())
        );
        assert_eq!(pending.decide(ApprovalDecision::Reject), None);
    }

    #[test]
    fn shell_agent_phase_names_are_official() {
        for name in [
            "idle",
            "streaming",
            "awaiting_approval",
            "awaiting_user_input",
            "executing",
            "observing",
            "cancelled",
        ] {
            assert!(ShellAgentPhase::from_id(name).is_some(), "{name}");
        }
    }

    #[tokio::test]
    async fn mock_echo_prompt_proposes_that_echo_not_ls() {
        let evs = LabeledMockProvider::new()
            .collect_all(
                StreamSession::new("tab-fixture-1", "只生令: echo MOCK-ROUND4")
                    .labeled_mock()
                    .with_target("本地 SSH 夹具 · 127.0.0.1:9 · 会话 tab-fixture-1"),
            )
            .await
            .unwrap();
        let cmd = evs
            .iter()
            .find_map(|e| match e {
                AiEvent::CommandProposed(c) => Some(c.clone()),
                _ => None,
            })
            .expect("proposal");
        assert_eq!(cmd.command, "echo MOCK-ROUND4");
        assert_ne!(cmd.command, "ls -la");
        assert!(!cmd.auto_execute);
        assert!(!cmd.dangerous);
        let preview = cmd.execution_preview();
        assert!(preview.contains("echo MOCK-ROUND4"), "{preview}");
        assert!(preview.contains("tab-fixture-1"), "{preview}");
        assert!(preview.contains("当前夹具会话"), "{preview}");
        assert!(!preview.contains("将在主机执行"), "{preview}");
        // A second, different echo must not reuse the first or ls -la.
        let evs2 = LabeledMockProvider::new()
            .collect_all(
                StreamSession::new("tab-fixture-1", "只生令: echo OTHER-TOKEN")
                    .labeled_mock()
                    .with_target("本地 SSH 夹具 · 会话 tab-fixture-1"),
            )
            .await
            .unwrap();
        let cmd2 = evs2
            .iter()
            .find_map(|e| match e {
                AiEvent::CommandProposed(c) => Some(c.clone()),
                _ => None,
            })
            .unwrap();
        assert_eq!(cmd2.command, "echo OTHER-TOKEN");
    }

    #[test]
    fn command_from_prompt_recognizes_echo_and_does_not_default_ls() {
        assert_eq!(
            command_from_prompt("只生令: echo MOCK-ROUND4"),
            "echo MOCK-ROUND4"
        );
        assert_eq!(command_from_prompt("echo hello world"), "echo hello world");
        assert_eq!(command_from_prompt("帮我列出当前目录"), "ls -la");
        assert!(is_harmless_command("echo MOCK-ROUND4"));
        assert!(is_harmless_command("ls -la"));
        assert!(!is_harmless_command("rm -rf /tmp/x"));
        assert!(!is_harmless_command("echo hi && rm -rf /"));
    }

    #[test]
    fn approval_writes_only_harmless_command_to_named_session() {
        let pending = propose_from_prompt(
            "只生令: echo MOCK-ROUND4",
            "tab-a",
            "本地 SSH 夹具 · 会话 tab-a",
        );
        assert_eq!(pending.command, "echo MOCK-ROUND4");
        assert!(matches!(
            resolve_approved_write(&pending, ApprovalDecision::Cancel, "tab-a"),
            ApprovalOutcome::Cancelled
        ));
        assert!(matches!(
            resolve_approved_write(&pending, ApprovalDecision::Approve, "tab-b"),
            ApprovalOutcome::Refused { .. }
        ));
        match resolve_approved_write(&pending, ApprovalDecision::Approve, "tab-a") {
            ApprovalOutcome::Write { session_id, bytes } => {
                assert_eq!(session_id, "tab-a");
                assert_eq!(
                    bytes,
                    b"echo MOCK-ROUND4\r"
                );
            }
            other => panic!("expected write, got {other:?}"),
        }
        let danger = propose_from_prompt("rm -rf /tmp/not-used", "tab-a", "夹具 tab-a");
        assert!(danger.dangerous);
        assert!(matches!(
            resolve_approved_write(&danger, ApprovalDecision::Approve, "tab-a"),
            ApprovalOutcome::NeedSecondConfirm
        ));
        // Even after second confirm, destructive commands are not written.
        assert!(matches!(
            resolve_approved_write(&danger, ApprovalDecision::ConfirmDanger, "tab-a"),
            ApprovalOutcome::Refused { .. }
        ));
    }
}

pub mod configured;

pub mod protocol_fixture;

pub mod provider_checks;
