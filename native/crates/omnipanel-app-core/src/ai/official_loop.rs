//! Adapter that drives the extracted official `InternalOrchestrator::run_turn`
//! from this independent copy.
//!
//! Evidence of reuse: official IR + tool loop + `ToolExecutor` wait-for-approval
//! (the official orchestrator emits a complete `ToolCall` then calls `execute`
//! immediately; approval belongs in the executor). This is not a second mock
//! business loop that invents its own tool protocol.
//!
//! Remaining gaps are listed in `OFFICIAL_CORE_GAPS` and
//! `crates/omnipanel-ai-core/ORIGIN.md`. Local HTTP SSE / tool-call fixtures
//! are labeled and never call an external model.

use std::pin::Pin;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::task::{Context, Poll};
use std::time::Duration;

use anyhow::{Context as AnyhowContext, Result, bail};
use async_trait::async_trait;
use futures_util::Stream;
use futures_util::StreamExt;
use tokio::sync::{mpsc, oneshot};

use omnipanel_ai::orchestrator::{
    AiContextBundle, InternalChatRequest, InternalOrchestrator, InternalToolsMode, ToolExecutor,
};
use omnipanel_ai::provider::AiProvider as OfficialAiProvider;
use omnipanel_ai::types::{ChatRequest, ChatResponse, FunctionDef, ModelInfo, ToolDef};
use omnipanel_ai::{StopReason, StreamEvent};

/// Adapter: shared `parse_sse_line` (anyhow error) → local string error shape used by the SSE loop.
fn parse_openai_sse_data(data: &str) -> Vec<Result<StreamEvent, String>> {
    let mut events = Vec::new();
    omnipanel_ai::providers::openai::parse_sse_line(data.trim(), &mut events);
    events.into_iter().map(|ev| ev.map_err(|e| e.to_string())).collect()
}

use super::http_fixture::LabeledHttpFixture;
use super::propose::{
    ApprovalOutcome, SECOND_FIXTURE_COMMAND, command_from_prompt, propose_from_prompt,
    resolve_approved_write, wants_multi_step_followup,
};
use super::sse::{HTTP_FIXTURE_MODEL, HTTP_FIXTURE_TOKEN};
use super::types::{AiError, AiEvent, ApprovalDecision, PendingCommand};
use crate::pty_capture::{
    CaptureOutcome, PTY_CAPTURE_DEFAULT_TIMEOUT, PtyExecBridge, TOOL_RESULT_HEADER,
};
use crate::table::CancelToken;
use crate::task::{DeliveryGate, RequestId, TaskKind};

/// Honest list of official pieces this extract / adapter does not claim.
pub const OFFICIAL_CORE_GAPS: &[&str] = &[
    "did not path-depend the whole official omnipanel-ai crate or omnipanel-store",
    "only one explicit OpenAI-compatible native config; no full provider registry or ~/.omnipd prompts",
    "no frontend Block / xterm Shell Agent decorations",
    "no frontend ShellAgent observing/autocontinue; only explicit-turn official tool-result follow-up",
    "no in-card command edit",
    "no omnipanel-agent-session crate",
    "omni_ssh_exec / omni_ask_user / omni_web_* are not executed here",
    "no official frontend observing/autocontinue; tool_result is bounded actual PTY capture only when OSC 133 D is seen",
];

pub const OFFICIAL_FIXTURE_LABEL: &str = "本地官方编排 IR/SSE 夹具，不是真实模型";

const OFFICIAL_BACKEND_ID: &str = "http:native-http-fixture::native-http-fixture";

/// Oneshot slot so the GUI / tests can resolve a waiting official `ToolExecutor`.
#[derive(Clone, Default)]
pub struct ApprovalSlot {
    inner: Arc<Mutex<Option<oneshot::Sender<ApprovalDecision>>>>,
}

impl ApprovalSlot {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn arm(&self, tx: oneshot::Sender<ApprovalDecision>) {
        *self.inner.lock().expect("approval slot") = Some(tx);
    }

    pub fn submit(&self, decision: ApprovalDecision) -> bool {
        match self.inner.lock().expect("approval slot").take() {
            Some(tx) => tx.send(decision).is_ok(),
            None => false,
        }
    }

    pub fn close_unapproved(&self) {
        let _ = self.submit(ApprovalDecision::Cancel);
    }
}

type WriteSink = Arc<dyn Fn(String, Vec<u8>) + Send + Sync>;

struct ApprovingToolExecutor {
    label: String,
    orchestrator_cancel: Arc<AtomicBool>,
    session_id: String,
    target_label: String,
    request_id: RequestId,
    event_tx: mpsc::Sender<Result<AiEvent, AiError>>,
    slot: ApprovalSlot,
    cancel: CancelToken,
    /// Writes the approved command to the named fixture session only.
    /// The executor starts PTY capture first so the sink must not write a
    /// different tab, and success is not reported until OSC 133 D arrives.
    sink: Option<WriteSink>,
    bridge: Option<Arc<PtyExecBridge>>,
    capture_timeout: Duration,
}

#[async_trait]
impl ToolExecutor for ApprovingToolExecutor {
    async fn execute(&self, _tool_call_id: &str, name: &str, arguments: &str) -> (String, bool) {
        let label = &self.label;
        if self.cancel.is_cancelled() {
            self.orchestrator_cancel.store(true, Ordering::SeqCst);
            return ("已取消，未执行".into(), false);
        }
        if name != "omni_terminal_exec" {
            return (format!("本切片未执行工具 {name}（{label}）"), false);
        }
        let command = match serde_json::from_str::<serde_json::Value>(arguments)
            .ok()
            .and_then(|v| v.get("command").and_then(|c| c.as_str()).map(str::to_owned))
            .filter(|s| !s.trim().is_empty() && s.len() <= 16384)
        {
            Some(c) => c,
            None => {
                return (
                    "工具参数无效：需要完整非空command字符串；未执行".into(),
                    false,
                );
            }
        };
        let mut pending = propose_from_prompt(
            &format!("只生令: {command}"),
            &self.session_id,
            &self.target_label,
        );
        pending.command = command;
        pending.dangerous =
            super::propose::is_harmless_command(&pending.command) == false || pending.dangerous;
        // Recompute confirm labels after forcing the exact tool command.
        if pending.dangerous {
            pending.second_confirm_label = Some("确认执行".into());
        }
        let (tx, rx) = oneshot::channel();
        self.slot.arm(tx);
        let _ = self
            .event_tx
            .send(Ok(AiEvent::CommandProposed(pending.clone())))
            .await;
        let mut rx = rx;
        loop {
            if self.cancel.is_cancelled() {
                self.slot.close_unapproved();
                return (format!("已取消，未执行（{label}）"), false);
            }
            tokio::select! {
                biased;
                decision = &mut rx => {
                    let decision = match decision {
                        Ok(d) => d,
                        Err(_) => {
                            return (format!("批准通道已关闭，未执行（{label}）"), false);
                        }
                    };
                    return match resolve_approved_write(&pending, decision, &self.session_id) {
                        ApprovalOutcome::Write { session_id, bytes } => {
                            if session_id != self.session_id {
                                return (
                                    format!("提案会话与当前 tab 不一致，未写入（{label}）"),
                                    false,
                                );
                            }
                            let Some(bridge) = &self.bridge else {
                                return (
                                    format!("没有 PTY 捕获桥，拒绝用 stub 冒充成功（{label}）"),
                                    false,
                                );
                            };
                            if let Some(sink) = &self.sink {
                                // Fixture/backend owns this write and must arm first.
                                bridge.ensure_started(&session_id, self.request_id, &pending.command);
                                sink(session_id.clone(), bytes);
                            } else if !bridge.has_capture_for(&session_id, self.request_id, &pending.command) {
                                // Native UI arms before writing, then resolves approval.
                                // Never erase a fast completed result by rearming here.
                                return ("批准执行缺少匹配的 PTY 捕获，未报告成功".into(), false);
                            }
                            let outcome = bridge
                                .wait(
                                    &session_id,
                                    self.request_id,
                                    &self.cancel,
                                    self.capture_timeout,
                                )
                                .await;
                            if self.cancel.is_cancelled() && !matches!(outcome, CaptureOutcome::Cancelled { .. }) {
                                let cancelled = CaptureOutcome::Cancelled {
                                    session_id: session_id.clone(),
                                    request_id: self.request_id,
                                };
                                bridge.abort(&session_id, Some(self.request_id), cancelled.clone());
                                return (cancelled.tool_result(), false);
                            }
                            let text = outcome.tool_result();
                            // Never treat a canceled/timeout/close as success.
                            (text, outcome.is_success())
                        }
                        ApprovalOutcome::NeedSecondConfirm => {
                            // First click is not enough; wait for a second decision.
                            let (tx2, rx2) = oneshot::channel();
                            self.slot.arm(tx2);
                            rx = rx2;
                            continue;
                        }
                        ApprovalOutcome::Cancelled => {
                            self.cancel.cancel();self.orchestrator_cancel.store(true,Ordering::SeqCst);
                            (format!("已取消，未执行（{label}）"), false)
                        }
                        ApprovalOutcome::Refused { message } => {self.cancel.cancel();self.orchestrator_cancel.store(true,Ordering::SeqCst);(message, false)},
                    };
                }
                _ = tokio::time::sleep(Duration::from_millis(20)) => {
                    continue;
                }
            }
        }
    }
}

fn command_from_tool_args(arguments: &str) -> String {
    if let Ok(value) = serde_json::from_str::<serde_json::Value>(arguments) {
        if let Some(cmd) = value.get("command").and_then(|v| v.as_str()) {
            if !cmd.trim().is_empty() {
                return cmd.to_string();
            }
        }
    }
    command_from_prompt(arguments)
}

pub fn official_terminal_tool() -> ToolDef {
    ToolDef {
        tool_type: "function".into(),
        function: FunctionDef {
            name: "omni_terminal_exec".into(),
            description: "Run a command in the current tab PTY. Never auto-execute; the native adapter waits for explicit approval.".into(),
            parameters: serde_json::json!({
                "type": "object",
                "properties": {
                    "command": { "type": "string", "description": "The shell command" }
                },
                "required": ["command"]
            }),
        },
    }
}

fn official_chat_request(prompt: &str, session_id: &str) -> InternalChatRequest {
    InternalChatRequest {
        conversation_id: session_id.to_string(),
        user_text: prompt.to_string(),
        backend_id: OFFICIAL_BACKEND_ID.into(),
        context: AiContextBundle {
            cwd: None,
            workspace_id: None,
            terminal_session_id: Some(session_id.to_string()),
            terminal_session_type: Some("fixture".into()),
            env_tag: Some("native-mvp-offline-fixture".into()),
            resource_id: None,
            terminal_context_append: None,
            module_context_append: None,
        },
        history: None,
        tools_mode: InternalToolsMode::DirectInject {
            module_filter: None,
            tool_allowlist: Some(vec!["omni_terminal_exec".into()]),
        },
        http_provider: None,
        system_append: Some(format!(
            "This is {OFFICIAL_FIXTURE_LABEL}. Do not claim to be a real model."
        )),
        pure_text: false,
        reasoning_effort: Some("low".into()),
        agent_id: Some("terminal".into()),
    }
}

fn map_official_event(evt: StreamEvent, session_id: &str, label: &str) -> Option<AiEvent> {
    match evt {
        StreamEvent::ReasoningDelta { text } if !text.is_empty() => {
            Some(AiEvent::Thinking { text })
        }
        StreamEvent::ContentDelta { text } if !text.is_empty() => Some(AiEvent::TextDelta { text }),
        StreamEvent::Error { message } => Some(AiEvent::Failed {
            session_id: session_id.to_string(),
            message: format!("{message}（{label}）"),
        }),
        StreamEvent::Done {
            stop_reason: StopReason::Cancelled,
        } => Some(AiEvent::Cancelled {
            session_id: session_id.to_string(),
        }),
        StreamEvent::Done {
            stop_reason: StopReason::ToolUse,
        } => None, // tool loop continues; do not end the UI stream
        StreamEvent::Done { .. } => Some(AiEvent::Done {
            session_id: session_id.to_string(),
        }),
        StreamEvent::ToolCall { name, .. } => Some(AiEvent::Notice {
            text: format!("官方编排工具调用 {name}；逐tool等待明确批准（{label}）"),
        }),
        StreamEvent::ToolCallUpdate { .. } | StreamEvent::Usage { .. } => None,
        StreamEvent::PermissionRequest { .. } => Some(AiEvent::Notice {
            text: format!("收到 PermissionRequest，本切片仍走确认卡片（{OFFICIAL_FIXTURE_LABEL}）"),
        }),
        StreamEvent::ReasoningDelta { .. } | StreamEvent::ContentDelta { .. } => None,
    }
}

/// Drive one official `run_turn`. Events (thinking / stream / confirm card /
/// follow-up / terminal) are pushed to `event_tx`. Never writes a PTY unless
/// a `sink` is provided (tests). The GUI writes on its own confirm path.
pub async fn run_labeled_official_turn(
    provider: Arc<dyn OfficialAiProvider>,
    prompt: String,
    session_id: String,
    target_label: String,
    request_id: RequestId,
    cancel: CancelToken,
    event_tx: mpsc::Sender<Result<AiEvent, AiError>>,
    slot: ApprovalSlot,
    sink: Option<WriteSink>,
    bridge: Option<Arc<PtyExecBridge>>,
    capture_timeout: Duration,
) -> Result<(), AiError> {
    run_configured_official_turn(
        provider,
        HTTP_FIXTURE_MODEL.into(),
        OFFICIAL_FIXTURE_LABEL.into(),
        prompt,
        session_id,
        target_label,
        request_id,
        cancel,
        event_tx,
        slot,
        sink,
        bridge,
        capture_timeout,
    )
    .await
}

pub async fn run_configured_official_turn(
    provider: Arc<dyn OfficialAiProvider>,
    model: String,
    label: String,
    prompt: String,
    session_id: String,
    target_label: String,
    request_id: RequestId,
    cancel: CancelToken,
    event_tx: mpsc::Sender<Result<AiEvent, AiError>>,
    slot: ApprovalSlot,
    sink: Option<WriteSink>,
    bridge: Option<Arc<PtyExecBridge>>,
    capture_timeout: Duration,
) -> Result<(), AiError> {
    let _ = event_tx
        .send(Ok(AiEvent::Notice {
            text: label.clone(),
        }))
        .await;
    let flag = Arc::new(AtomicBool::new(false));
    let cancel_flag = cancel.clone();
    let flag_bg = flag.clone();
    let watcher = tokio::spawn(async move {
        while !cancel_flag.is_cancelled() {
            tokio::time::sleep(Duration::from_millis(15)).await;
        }
        flag_bg.store(true, Ordering::SeqCst);
    });
    let executor = ApprovingToolExecutor {
        label: label.clone(),
        orchestrator_cancel: flag.clone(),
        session_id: session_id.clone(),
        target_label,
        request_id,
        event_tx: event_tx.clone(),
        slot,
        cancel: cancel.clone(),
        sink,
        bridge,
        capture_timeout,
    };
    let mut request = official_chat_request(&prompt, &session_id);
    request.backend_id = format!("http:openai-compatible::{model}");
    request.context.terminal_session_type = Some("current-terminal".into());
    request.context.env_tag = Some("native-explicit-provider".into());
    request.system_append=Some("Only explicitly requested terminal work. Every tool requires per-tool user approval; never assume authorization. Do not request credentials or claim unapproved execution.".into());
    let tools = vec![official_terminal_tool()];
    let tx = event_tx.clone();
    let failed = Arc::new(AtomicBool::new(false));
    let fail_event = failed.clone();
    let overflow = Arc::new(AtomicBool::new(false));
    let overflow_event = overflow.clone();
    let overflow_cancel = cancel.clone();
    let sid = session_id.clone();
    let event_label = label.clone();
    let turn = InternalOrchestrator::run_turn(
        provider.as_ref(),
        &model,
        &request,
        Some(tools),
        Some(&executor),
        move |evt| {
            if matches!(evt, StreamEvent::Error { .. }) {
                fail_event.store(true, Ordering::SeqCst);
            }
            if let Some(mapped) = map_official_event(evt, &sid, &event_label) {
                if tx.try_send(Ok(mapped)).is_err() {
                    overflow_event.store(true, Ordering::SeqCst);
                    overflow_cancel.cancel();
                }
            }
        },
        flag,
    );
    tokio::pin!(turn);
    let result = loop {
        tokio::select! {result=&mut turn=>break result,_=tokio::time::sleep(Duration::from_millis(20))=>{if cancel.is_cancelled(){break Ok(())}}}
    };
    watcher.abort();
    if overflow.load(Ordering::SeqCst) {
        let _ = event_tx
            .send(Ok(AiEvent::Failed {
                session_id: session_id.clone(),
                message: "Provider流式事件背压：请求已停止，未将不完整内容作为执行授权".into(),
            }))
            .await;
        return Err(AiError::Failed("stream event backpressure".into()));
    }
    match result {
        Ok(()) => {
            if cancel.is_cancelled() {
                let _ = event_tx
                    .send(Ok(AiEvent::Cancelled {
                        session_id: session_id.clone(),
                    }))
                    .await;
            } else if !failed.load(Ordering::SeqCst) {
                let _ = event_tx
                    .send(Ok(AiEvent::Done {
                        session_id: session_id.clone(),
                    }))
                    .await;
            }
            Ok(())
        }
        Err(err) => {
            let _ = event_tx
                .send(Ok(AiEvent::Failed {
                    session_id: session_id.clone(),
                    message: format!("{err}（{label}）"),
                }))
                .await;
            Err(AiError::Failed(err))
        }
    }
}

/// In-process official-IR fixture used by the GUI mock path so 思考 / 流式
/// remain screenshotable, while still going through `InternalOrchestrator`.
pub struct OfficialIrScriptedProvider {
    observable: bool,
}

impl OfficialIrScriptedProvider {
    pub fn for_gui() -> Self {
        Self { observable: true }
    }

    pub fn fast() -> Self {
        Self { observable: false }
    }
}

fn request_has_tool_result(request: &ChatRequest) -> bool {
    request
        .messages
        .iter()
        .any(|m| matches!(m.role, omnipanel_ai::types::Role::Tool))
}

fn last_user_text(request: &ChatRequest) -> String {
    request
        .messages
        .iter()
        .rev()
        .find(|m| matches!(m.role, omnipanel_ai::types::Role::User))
        .map(|m| m.content.clone())
        .unwrap_or_default()
}

/// Official `run_turn` appends a `tool_round_followup` User message after
/// each tool result. Multi-step intent lives on the original user prompt,
/// so scan every User message rather than only the last one.
fn all_user_text(request: &ChatRequest) -> String {
    request
        .messages
        .iter()
        .filter(|m| matches!(m.role, omnipanel_ai::types::Role::User))
        .map(|m| m.content.as_str())
        .collect::<Vec<_>>()
        .join(
            "
",
        )
}

#[async_trait]
impl OfficialAiProvider for OfficialIrScriptedProvider {
    fn name(&self) -> &str {
        "official-ir-scripted-fixture-not-a-real-model"
    }

    fn models(&self) -> Vec<ModelInfo> {
        vec![ModelInfo {
            id: HTTP_FIXTURE_MODEL.into(),
            name: OFFICIAL_FIXTURE_LABEL.into(),
            provider: "native-fixture".into(),
            context_window: None,
        }]
    }

    async fn chat(&self, _request: ChatRequest) -> Result<ChatResponse> {
        bail!("non-stream chat is not used by official run_turn（{OFFICIAL_FIXTURE_LABEL}）")
    }

    async fn chat_stream(
        &self,
        request: ChatRequest,
    ) -> Result<Pin<Box<dyn Stream<Item = Result<StreamEvent, anyhow::Error>> + Send>>> {
        let delay = if self.observable {
            Duration::from_millis(350)
        } else {
            Duration::from_millis(5)
        };
        let think = if self.observable {
            Duration::from_millis(400)
        } else {
            Duration::from_millis(5)
        };
        let followup = request_has_tool_result(&request);
        let user = last_user_text(&request);
        let command = command_from_prompt(&user);
        let (tx, rx) = mpsc::unbounded_channel();
        tokio::spawn(async move {
            let send = |evt: StreamEvent| {
                let _ = tx.send(Ok(evt));
            };
            if followup {
                let tool_count = request
                    .messages
                    .iter()
                    .filter(|m| matches!(m.role, omnipanel_ai::types::Role::Tool))
                    .count();
                if wants_multi_step_followup(&all_user_text(&request), tool_count) {
                    tokio::time::sleep(delay).await;
                    send(StreamEvent::ContentDelta {
                        text: format!(
                            "已消费上一条真实输出（{OFFICIAL_FIXTURE_LABEL}）。将再提议一条命令，仍需确认，不会自动执行。\n"
                        ),
                    });
                    tokio::time::sleep(delay).await;
                    let args = serde_json::json!({ "command": SECOND_FIXTURE_COMMAND }).to_string();
                    send(StreamEvent::ToolCall {
                        id: "call_native_fixture_2".into(),
                        name: "omni_terminal_exec".into(),
                        arguments: args,
                    });
                    send(StreamEvent::Done {
                        stop_reason: StopReason::ToolUse,
                    });
                    return;
                }
                let tool = request
                    .messages
                    .iter()
                    .rev()
                    .find(|m| matches!(m.role, omnipanel_ai::types::Role::Tool))
                    .map(|m| m.content.clone())
                    .unwrap_or_default();
                tokio::time::sleep(delay).await;
                send(StreamEvent::ContentDelta {
                    text: format!("已消费工具结果（{OFFICIAL_FIXTURE_LABEL}）\n"),
                });
                tokio::time::sleep(delay).await;
                send(StreamEvent::ContentDelta { text: tool });
                send(StreamEvent::Done {
                    stop_reason: StopReason::EndTurn,
                });
                return;
            }
            tokio::time::sleep(think).await;
            send(StreamEvent::ReasoningDelta {
                text: "夹具思考：准备通过官方编排提出命令（不是真实模型）".into(),
            });
            tokio::time::sleep(delay).await;
            send(StreamEvent::ContentDelta {
                text: format!("[{OFFICIAL_FIXTURE_LABEL}]\n"),
            });
            tokio::time::sleep(delay).await;
            send(StreamEvent::ContentDelta {
                text: "建议在当前夹具会话执行以下命令，需确认，不会自动执行。".into(),
            });
            tokio::time::sleep(delay).await;
            let args = serde_json::json!({ "command": command }).to_string();
            send(StreamEvent::ToolCall {
                id: "call_native_fixture".into(),
                name: "omni_terminal_exec".into(),
                arguments: args,
            });
            send(StreamEvent::Done {
                stop_reason: StopReason::ToolUse,
            });
        });
        Ok(Box::pin(UnboundedResultStream { rx }))
    }
}

struct UnboundedResultStream<T> {
    rx: mpsc::UnboundedReceiver<T>,
}

impl<T> Stream for UnboundedResultStream<T> {
    type Item = T;
    fn poll_next(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Option<T>> {
        self.get_mut().rx.poll_recv(cx)
    }
}

fn assert_loopback_url(base: &str) -> Result<()> {
    let url = reqwest::Url::parse(base).context("official fixture base url")?;
    let host = url.host_str().unwrap_or("");
    if !matches!(host, "127.0.0.1" | "localhost" | "::1") {
        bail!("official fixture provider refuses non-loopback URL（不会把终端输出发到外部）");
    }
    Ok(())
}

/// Loopback HTTP provider that speaks official SSE / tool-call IR. Labeled;
/// accepts only the fixture token. Terminal tool_results are never sent off-box.
pub struct OfficialHttpSseProvider {
    pub base_url: String,
    pub token: String,
}

#[async_trait]
impl OfficialAiProvider for OfficialHttpSseProvider {
    fn name(&self) -> &str {
        "official-http-sse-fixture-not-a-real-model"
    }

    fn models(&self) -> Vec<ModelInfo> {
        vec![ModelInfo {
            id: HTTP_FIXTURE_MODEL.into(),
            name: OFFICIAL_FIXTURE_LABEL.into(),
            provider: "native-http-fixture".into(),
            context_window: None,
        }]
    }

    async fn chat(&self, _request: ChatRequest) -> Result<ChatResponse> {
        bail!("non-stream chat is not used by official run_turn（{OFFICIAL_FIXTURE_LABEL}）")
    }

    async fn chat_stream(
        &self,
        request: ChatRequest,
    ) -> Result<Pin<Box<dyn Stream<Item = Result<StreamEvent, anyhow::Error>> + Send>>> {
        assert_loopback_url(&self.base_url)?;
        let url = format!(
            "{}/v1/chat/completions",
            self.base_url.trim_end_matches('/')
        );
        let token = self.token.clone();
        let client = reqwest::Client::builder()
            .no_proxy()
            .build()
            .context("official fixture http client")?;
        let mut body = serde_json::to_value(&request).context("serialize official chat request")?;
        if let Some(obj) = body.as_object_mut() {
            obj.insert("stream".into(), serde_json::Value::Bool(true));
        }
        let response = client
            .post(url)
            .header("Authorization", format!("Bearer {token}"))
            .header("Content-Type", "application/json")
            .json(&body)
            .send()
            .await
            .context("official fixture POST")?;
        if !response.status().is_success() {
            let status = response.status();
            let text = response.text().await.unwrap_or_default();
            bail!("official fixture HTTP {status}: {text}");
        }
        let (tx, rx) = mpsc::unbounded_channel();
        tokio::spawn(async move {
            let mut stream = response.bytes_stream();
            let mut buf = String::new();
            while let Some(chunk) = stream.next().await {
                match chunk {
                    Ok(bytes) => {
                        buf.push_str(&String::from_utf8_lossy(&bytes));
                        while let Some(pos) = buf.find('\n') {
                            let mut line = buf[..pos].to_string();
                            buf.drain(..=pos);
                            if line.ends_with('\r') {
                                line.pop();
                            }
                            let line = line.trim();
                            if line.is_empty() || line.starts_with(':') {
                                continue;
                            }
                            let data = line.strip_prefix("data:").map(str::trim).unwrap_or(line);
                            if data == "[DONE]" {
                                return;
                            }
                            for ev in parse_openai_sse_data(data) {
                                match ev {
                                    Ok(evt) => {
                                        if tx.send(Ok(evt)).is_err() {
                                            return;
                                        }
                                    }
                                    Err(err) => {
                                        let _ = tx.send(Err(anyhow::anyhow!(err)));
                                        return;
                                    }
                                }
                            }
                        }
                    }
                    Err(err) => {
                        let _ = tx.send(Err(anyhow::anyhow!(err)));
                        return;
                    }
                }
            }
        });
        Ok(Box::pin(UnboundedResultStream { rx }))
    }
}

pub struct OfficialTurnEvents {
    pub rx: mpsc::Receiver<Result<AiEvent, AiError>>,
    pub slot: ApprovalSlot,
}

/// GUI mock path: official IR scripted provider + official `run_turn`.
pub fn spawn_gui_official_turn(
    runtime: &tokio::runtime::Handle,
    prompt: String,
    session_id: String,
    target_label: String,
    request_id: RequestId,
    cancel: CancelToken,
    bridge: Arc<PtyExecBridge>,
) -> OfficialTurnEvents {
    let (tx, rx) = mpsc::channel(32);
    let slot = ApprovalSlot::new();
    let slot_bg = slot.clone();
    runtime.spawn(async move {
        let provider = Arc::new(OfficialIrScriptedProvider::for_gui());
        let _ = run_labeled_official_turn(
            provider,
            prompt,
            session_id,
            target_label,
            request_id,
            cancel,
            tx,
            slot_bg,
            None, // GUI writes the PTY itself after starting capture
            Some(bridge),
            PTY_CAPTURE_DEFAULT_TIMEOUT,
        )
        .await;
    });
    OfficialTurnEvents { rx, slot }
}

async fn wait_for_proposal(
    rx: &mut mpsc::Receiver<Result<AiEvent, AiError>>,
    secs: u64,
) -> Result<PendingCommand> {
    let deadline = tokio::time::Instant::now() + Duration::from_secs(secs);
    while tokio::time::Instant::now() < deadline {
        match tokio::time::timeout(Duration::from_millis(200), rx.recv()).await {
            Ok(Some(Ok(AiEvent::CommandProposed(cmd)))) => return Ok(cmd),
            Ok(Some(Ok(_))) => continue,
            Ok(Some(Err(err))) => bail!("official proposal failed: {err}"),
            Ok(None) | Err(_) => continue,
        }
    }
    bail!("official loop never proposed a command")
}

async fn drain_events(
    rx: &mut mpsc::Receiver<Result<AiEvent, AiError>>,
    millis: u64,
) -> Result<Vec<AiEvent>> {
    let mut evs = Vec::new();
    while let Ok(Some(ev)) = tokio::time::timeout(Duration::from_millis(millis), rx.recv()).await {
        match ev {
            Ok(AiEvent::Failed { message, .. }) => bail!("official follow-up failed: {message}"),
            Ok(item) => evs.push(item),
            Err(err) => bail!("official event error: {err}"),
        }
    }
    Ok(evs)
}

/// Shared reproduction used by `cargo test` and `--self-test`.
/// Drives official `run_turn` over a loopback HTTP SSE fixture **and** a
/// live fixture PTY, so tool_result is the real command transcript.
pub async fn exercise_official_http_orchestrator() -> Result<()> {
    use crate::{
        ShellPromptTracker, SshLinkEvent, VtTerminal, connect_local_session,
        start_local_ssh_fixture,
    };
    use omnipanel_ssh::{SshAuth, SshConfig};

    let ssh_fx = start_local_ssh_fixture().await?;
    let cfg = SshConfig {
        host: ssh_fx.host.clone(),
        port: ssh_fx.port,
        user: ssh_fx.user.clone(),
        auth: SshAuth::Password {
            password: ssh_fx.password.clone(),
        },
        public_ip: None,
    };
    let link = connect_local_session(cfg, 80, 24).await?;
    let bridge = Arc::new(PtyExecBridge::new());
    let pump_stop = CancelToken::new();
    let pump_link = link.clone();
    let pump_bridge = bridge.clone();
    let pump_stop2 = pump_stop.clone();
    let pump = tokio::spawn(async move {
        let mut vt = VtTerminal::new(80, 24);
        let mut tracker = ShellPromptTracker::new();
        loop {
            if pump_stop2.is_cancelled() {
                break;
            }
            match tokio::time::timeout(Duration::from_millis(100), pump_link.recv()).await {
                Ok(Some(SshLinkEvent::Data(bytes))) => {
                    vt.advance(&bytes);
                    let snap = vt.snapshot();
                    let marks = tracker.on_pty_bytes(&bytes, &snap.plain_text(), snap.alt_screen);
                    // The live tests below use a single fixture PTY and route
                    // bytes to the session that currently has an armed capture.
                    for sid in ["tab-official-ok", "tab-official-cancel", "tab-ir"] {
                        pump_bridge.on_pty_bytes(sid, &bytes, &marks);
                    }
                }
                Ok(Some(SshLinkEvent::Disconnected | SshLinkEvent::Exit(_))) => break,
                _ => {}
            }
        }
    });
    // Wait for the first trusted prompt / OSC hook.
    let deadline = tokio::time::Instant::now() + Duration::from_secs(8);
    while tokio::time::Instant::now() < deadline {
        tokio::time::sleep(Duration::from_millis(50)).await;
        // Heuristic: a later write will still work once the shell is up.
        // Give the hook time to emit the first A/D.
        if tokio::time::Instant::now() > deadline - Duration::from_secs(6) {
            break;
        }
    }
    tokio::time::sleep(Duration::from_millis(400)).await;

    let http = LabeledHttpFixture::start().await?;
    let provider = Arc::new(OfficialHttpSseProvider {
        base_url: http.base_url.clone(),
        token: HTTP_FIXTURE_TOKEN.to_string(),
    });
    let gate = DeliveryGate::new();

    // Cancel before write: no PTY bytes for the command.
    {
        let writes = Arc::new(Mutex::new(Vec::<(String, Vec<u8>)>::new()));
        let writes2 = writes.clone();
        let sink: WriteSink = Arc::new(move |sid, bytes| {
            writes2.lock().expect("writes").push((sid, bytes));
        });
        let (tx, mut rx) = mpsc::channel(32);
        let slot = ApprovalSlot::new();
        let cancel = CancelToken::new();
        let cancel2 = cancel.clone();
        let provider2 = provider.clone();
        let req = gate.begin("tab-official-cancel", TaskKind::AiStream);
        let join = tokio::spawn(async move {
            run_labeled_official_turn(
                provider2,
                "FIXTURE-TOOL-CALL echo MOCK-ROUND6".into(),
                "tab-official-cancel".into(),
                "本地 SSH 夹具 · 会话 tab-official-cancel".into(),
                req.id,
                cancel2,
                tx,
                slot,
                Some(sink),
                Some(Arc::new(PtyExecBridge::new())),
                PTY_CAPTURE_DEFAULT_TIMEOUT,
            )
            .await
        });
        let pending = wait_for_proposal(&mut rx, 5).await?;
        anyhow::ensure!(
            pending.command.contains("echo MOCK-ROUND6"),
            "{:?}",
            pending.command
        );
        anyhow::ensure!(!pending.auto_execute);
        cancel.cancel();
        let _ = join.await;
        let _ = drain_events(&mut rx, 50).await;
        anyhow::ensure!(
            writes.lock().expect("writes").is_empty(),
            "cancel must not write"
        );
    }

    // Approve current tab only; capture real PTY output as tool_result.
    {
        let writes = Arc::new(Mutex::new(Vec::<(String, Vec<u8>)>::new()));
        let writes2 = writes.clone();
        let sink_link = link.clone();
        let sink: WriteSink = Arc::new(move |sid, bytes| {
            writes2
                .lock()
                .expect("writes")
                .push((sid.clone(), bytes.clone()));
            if sid == "tab-official-ok" {
                let _ = sink_link.write(&bytes);
            }
        });
        let (tx, mut rx) = mpsc::channel(32);
        let slot = ApprovalSlot::new();
        let slot2 = slot.clone();
        let cancel = CancelToken::new();
        let provider2 = provider.clone();
        let bridge2 = bridge.clone();
        let req = gate.begin("tab-official-ok", TaskKind::AiStream);
        let join = tokio::spawn(async move {
            run_labeled_official_turn(
                provider2,
                "FIXTURE-TOOL-CALL echo MOCK-ROUND6".into(),
                "tab-official-ok".into(),
                "本地 SSH 夹具 · 会话 tab-official-ok".into(),
                req.id,
                cancel,
                tx,
                slot2,
                Some(sink),
                Some(bridge2),
                PTY_CAPTURE_DEFAULT_TIMEOUT,
            )
            .await
        });
        let pending = wait_for_proposal(&mut rx, 5).await?;
        anyhow::ensure!(pending.session_id == "tab-official-ok");
        anyhow::ensure!(pending.command.contains("echo MOCK-ROUND6"));
        match resolve_approved_write(&pending, ApprovalDecision::Approve, "tab-other") {
            ApprovalOutcome::Refused { .. } => {}
            other => bail!("expected isolation refuse, got {other:?}"),
        }
        anyhow::ensure!(slot.submit(ApprovalDecision::Approve));
        let _ = tokio::time::timeout(Duration::from_secs(8), join).await;
        let evs = drain_events(&mut rx, 400).await?;
        let got = writes.lock().expect("writes").clone();
        anyhow::ensure!(got.len() == 1, "expected one write, got {got:?}");
        anyhow::ensure!(got[0].0 == "tab-official-ok");
        anyhow::ensure!(!got.iter().any(|(sid, _)| sid == "tab-other"));
        let follow = evs
            .iter()
            .filter_map(|e| match e {
                AiEvent::TextDelta { text } => Some(text.as_str()),
                _ => None,
            })
            .collect::<Vec<_>>()
            .join("");
        anyhow::ensure!(
            follow.contains("MOCK-ROUND6"),
            "follow-up must consume real PTY output, got {follow:?} evs={evs:?}"
        );
        anyhow::ensure!(
            follow.contains("exit_code: 0") || follow.contains(TOOL_RESULT_HEADER),
            "follow-up must include the official tool_result, not a stub, got {follow:?}"
        );
        anyhow::ensure!(
            !follow.contains("命令已批准写入"),
            "must not treat the old stub as a real tool_result: {follow:?}"
        );
    }

    pump_stop.cancel();
    let _ = pump.await;
    link.disconnect().await;
    ssh_fx.shutdown();
    http.stop().await;
    Ok(())
}

/// Live fixture PTY: first echo is approved and captured, then a second
/// proposal must appear and still require confirmation. IR is the GUI path;
/// HTTP must speak the same documented request.
pub async fn exercise_official_multi_step() -> Result<()> {
    for mode in ["interactive", "external"] {
        exercise_official_multi_step_mode(mode).await?;
    }
    Ok(())
}

async fn exercise_official_multi_step_mode(mode: &'static str) -> Result<()> {
    use super::propose::{FIRST_DEFAULT_MULTI_STEP, MULTI_STEP_STANDALONE, SECOND_FIXTURE_COMMAND};
    use crate::{
        ShellPromptTracker, SshLinkEvent, VtTerminal, connect_local_session,
        start_local_ssh_fixture,
    };
    use omnipanel_ssh::{SshAuth, SshConfig};

    let clipboard = include_str!("../../../../scripts/gui-round14-prompt.txt")
        .lines()
        .next()
        .expect("public fixture first line");
    anyhow::ensure!(
        clipboard == MULTI_STEP_STANDALONE,
        "public fixture file first line changed"
    );
    let prompt = clipboard.to_string();
    let ir_sid = if mode == "interactive" {
        "tab-interactive-multi-ir"
    } else {
        "tab-external-multi-ir"
    };
    let http_sid = if mode == "interactive" {
        "tab-interactive-multi-http"
    } else {
        "tab-external-multi-http"
    };
    anyhow::ensure!(prompt.chars().count() == 11);
    eprintln!(
        "[fixture-input-live] source=file-first-line mode={mode} chars=11 bytes={} exact_standalone=true hex={}",
        prompt.len(),
        prompt
            .bytes()
            .map(|b| format!("{b:02x}"))
            .collect::<String>()
    );
    let ssh_fx = start_local_ssh_fixture().await?;
    let cfg = SshConfig {
        host: ssh_fx.host.clone(),
        port: ssh_fx.port,
        user: ssh_fx.user.clone(),
        auth: SshAuth::Password {
            password: ssh_fx.password.clone(),
        },
        public_ip: None,
    };
    let link = connect_local_session(cfg, 80, 24).await?;
    // Exercise the exact public GUI sentence end-to-end: bracketed paste into
    // real readline -> trusted Enter classifier -> official provider -> PTY.
    let mut input_vt = VtTerminal::new(80, 24);
    let mut input_tracker = ShellPromptTracker::new();
    crate::shell_run::pump_until(
        &link,
        &mut input_vt,
        &mut input_tracker,
        Duration::from_secs(8),
        |vt, t| t.is_bare_prompt(&vt.snapshot().plain_text()),
    )
    .await?;
    let prompt = if mode == "interactive" {
        anyhow::ensure!(input_vt.bracketed_paste());
        link.write(&crate::encode_pty_paste(&prompt, true))?;
        crate::shell_run::pump_until(
            &link,
            &mut input_vt,
            &mut input_tracker,
            Duration::from_secs(8),
            |vt, _| vt.snapshot().plain_text().contains(MULTI_STEP_STANDALONE),
        )
        .await?;
        let typed = crate::apply_paste_to_line("", &prompt);
        let routed = crate::decide_passthrough_enter_at_pty(
            &input_tracker,
            false,
            &input_vt.snapshot().plain_text(),
            &typed,
            true,
            false,
            false,
        );
        let prompt = match routed {
            super::PassthroughDecision::RouteAi { query } => query,
            other => bail!("exact fixture Enter failed: {other:?}"),
        };
        anyhow::ensure!(prompt == MULTI_STEP_STANDALONE);
        eprintln!("[fixture-route-live] chars=11 exact_standalone=true route=AI text={prompt}");
        link.write(&[0x15])?;
        crate::shell_run::pump_until(
            &link,
            &mut input_vt,
            &mut input_tracker,
            Duration::from_secs(8),
            |vt, _| !vt.snapshot().plain_text().contains(MULTI_STEP_STANDALONE),
        )
        .await?;
        prompt
    } else {
        // Exact file first line -> command-bar paste value -> explicit Enter.
        // No PTY byte may be written by this paste/submission before approval.
        let input_value = clipboard.replace('\n', " ").replace('\r', " ");
        anyhow::ensure!(input_value == clipboard);
        anyhow::ensure!(input_tracker.state == crate::ShellRunState::Idle);
        anyhow::ensure!(!input_vt.snapshot().plain_text().contains(clipboard));
        eprintln!(
            "[fixture-route-live] mode=external chars=11 bytes=33 exact_standalone=true route=AI pty_writes_before_approval=0"
        );
        input_value
    };
    let bridge = Arc::new(PtyExecBridge::new());
    let pump_stop = CancelToken::new();
    let pump_link = link.clone();
    let pump_bridge = bridge.clone();
    let pump_stop2 = pump_stop.clone();
    let pump = tokio::spawn(async move {
        let mut vt = VtTerminal::new(80, 24);
        let mut tracker = ShellPromptTracker::new();
        loop {
            if pump_stop2.is_cancelled() {
                break;
            }
            match tokio::time::timeout(Duration::from_millis(100), pump_link.recv()).await {
                Ok(Some(SshLinkEvent::Data(bytes))) => {
                    vt.advance(&bytes);
                    let snap = vt.snapshot();
                    let marks = tracker.on_pty_bytes(&bytes, &snap.plain_text(), snap.alt_screen);
                    for sid in [ir_sid, http_sid] {
                        pump_bridge.on_pty_bytes(sid, &bytes, &marks);
                    }
                }
                Ok(Some(SshLinkEvent::Disconnected | SshLinkEvent::Exit(_))) => break,
                _ => {}
            }
        }
    });
    tokio::time::sleep(Duration::from_millis(800)).await;

    // --- IR (the GUI provider): approve first, cancel second, only one write ---
    {
        let writes = Arc::new(Mutex::new(Vec::<(String, Vec<u8>)>::new()));
        let writes2 = writes.clone();
        let sink_link = link.clone();
        let sink: WriteSink = Arc::new(move |sid, bytes| {
            writes2
                .lock()
                .expect("writes")
                .push((sid.clone(), bytes.clone()));
            if sid == ir_sid {
                let _ = sink_link.write(&bytes);
            }
        });
        let (tx, mut rx) = mpsc::channel(32);
        let slot = ApprovalSlot::new();
        let slot2 = slot.clone();
        let cancel = CancelToken::new();
        let bridge2 = bridge.clone();
        let prompt2 = prompt.clone();
        let req = RequestId::next();
        eprintln!("[fixture-unique-run] mode={mode} session={ir_sid} request={req:?} path=IR");
        let join = tokio::spawn(async move {
            let provider = Arc::new(OfficialIrScriptedProvider::fast());
            run_labeled_official_turn(
                provider,
                prompt2,
                ir_sid.into(),
                "本地 SSH 夹具 · 会话 tab-multi-ir".into(),
                req,
                cancel,
                tx,
                slot2,
                Some(sink),
                Some(bridge2),
                PTY_CAPTURE_DEFAULT_TIMEOUT,
            )
            .await
        });
        let first = wait_for_proposal(&mut rx, 8).await?;
        anyhow::ensure!(
            first.command == FIRST_DEFAULT_MULTI_STEP,
            "first command {:?}",
            first.command
        );
        eprintln!(
            "[fixture-proposal-live] mode={mode} session={ir_sid} request={req:?} path=IR step=1 command={}",
            first.command
        );
        anyhow::ensure!(!first.auto_execute, "first step must not auto-execute");
        anyhow::ensure!(slot.submit(ApprovalDecision::Approve));
        let second = wait_for_proposal(&mut rx, 20).await.map_err(|e| {
            anyhow::anyhow!("IR second proposal missing after real PTY result: {e}")
        })?;
        anyhow::ensure!(
            second.command == SECOND_FIXTURE_COMMAND,
            "second command {:?}",
            second.command
        );
        eprintln!(
            "[fixture-proposal-live] mode={mode} session={ir_sid} request={req:?} path=IR step=2 command={}",
            second.command
        );
        match bridge.completed(ir_sid, req) {
            Some(crate::CaptureOutcome::Finished {
                exit_code, output, ..
            }) => {
                anyhow::ensure!(exit_code == 0 && output.contains("MOCK-ROUND8-FIRST"));
                eprintln!(
                    "[fixture-result-live] mode={mode} session={ir_sid} request={req:?} exit={exit_code} contains_FIRST=true"
                );
            }
            other => bail!("first real PTY capture missing before second approval: {other:?}"),
        }
        anyhow::ensure!(!second.auto_execute, "second step must not auto-execute");
        anyhow::ensure!(slot.submit(ApprovalDecision::Cancel));
        let _ = tokio::time::timeout(Duration::from_secs(8), join).await;
        let got = writes.lock().expect("writes").clone();
        anyhow::ensure!(
            got.len() == 1,
            "cancel second must not write again, got {got:?}"
        );
        anyhow::ensure!(got[0].0 == ir_sid);
        let text = String::from_utf8_lossy(&got[0].1);
        anyhow::ensure!(
            text.contains(FIRST_DEFAULT_MULTI_STEP),
            "first write {text:?}"
        );
        anyhow::ensure!(
            !text.contains("MOCK-ROUND8-SECOND"),
            "second must not be written: {text:?}"
        );
    }

    // --- HTTP: same documented prompt; approve both; second write is real ---
    let http = LabeledHttpFixture::start().await?;
    {
        let writes = Arc::new(Mutex::new(Vec::<(String, Vec<u8>)>::new()));
        let writes2 = writes.clone();
        let sink_link = link.clone();
        let sink: WriteSink = Arc::new(move |sid, bytes| {
            writes2
                .lock()
                .expect("writes")
                .push((sid.clone(), bytes.clone()));
            if sid == http_sid {
                let _ = sink_link.write(&bytes);
            }
        });
        let (tx, mut rx) = mpsc::channel(32);
        let slot = ApprovalSlot::new();
        let slot2 = slot.clone();
        let cancel = CancelToken::new();
        let bridge2 = bridge.clone();
        let prompt2 = prompt.clone();
        let provider = Arc::new(OfficialHttpSseProvider {
            base_url: http.base_url.clone(),
            token: HTTP_FIXTURE_TOKEN.to_string(),
        });
        let req = RequestId::next();
        eprintln!("[fixture-unique-run] mode={mode} session={http_sid} request={req:?} path=HTTP");
        let join = tokio::spawn(async move {
            run_labeled_official_turn(
                provider,
                prompt2,
                http_sid.into(),
                "本地 SSH 夹具 · 会话 tab-multi-http".into(),
                req,
                cancel,
                tx,
                slot2,
                Some(sink),
                Some(bridge2),
                PTY_CAPTURE_DEFAULT_TIMEOUT,
            )
            .await
        });
        let first = wait_for_proposal(&mut rx, 8).await?;
        anyhow::ensure!(
            first.command == FIRST_DEFAULT_MULTI_STEP,
            "http first {:?}",
            first.command
        );
        eprintln!(
            "[fixture-proposal-live] mode={mode} session={http_sid} request={req:?} path=HTTP step=1 command={}",
            first.command
        );
        anyhow::ensure!(!first.auto_execute);
        anyhow::ensure!(slot.submit(ApprovalDecision::Approve));
        let second = wait_for_proposal(&mut rx, 20).await.map_err(|e| {
            anyhow::anyhow!("HTTP second proposal missing after real PTY result: {e}")
        })?;
        anyhow::ensure!(
            second.command == SECOND_FIXTURE_COMMAND,
            "http second {:?}",
            second.command
        );
        eprintln!(
            "[fixture-proposal-live] mode={mode} session={http_sid} request={req:?} path=HTTP step=2 command={}",
            second.command
        );
        anyhow::ensure!(!second.auto_execute);
        anyhow::ensure!(slot.submit(ApprovalDecision::Approve));
        let _ = tokio::time::timeout(Duration::from_secs(15), join).await;
        let evs = drain_events(&mut rx, 400).await?;
        let got = writes.lock().expect("writes").clone();
        anyhow::ensure!(got.len() == 2, "expected two writes, got {got:?}");
        anyhow::ensure!(got.iter().all(|(sid, _)| sid == http_sid));
        let first_txt = String::from_utf8_lossy(&got[0].1);
        let second_txt = String::from_utf8_lossy(&got[1].1);
        anyhow::ensure!(
            first_txt.contains(FIRST_DEFAULT_MULTI_STEP),
            "{first_txt:?}"
        );
        anyhow::ensure!(second_txt.contains("MOCK-ROUND8-SECOND"), "{second_txt:?}");
        let follow = evs
            .iter()
            .filter_map(|e| match e {
                AiEvent::TextDelta { text } => Some(text.as_str()),
                _ => None,
            })
            .collect::<Vec<_>>()
            .join("");
        anyhow::ensure!(
            follow.contains("MOCK-ROUND8-SECOND")
                || follow.contains("exit_code: 0")
                || follow.contains(TOOL_RESULT_HEADER),
            "second follow-up must consume real PTY output, got {follow:?} evs={evs:?}"
        );
        anyhow::ensure!(!follow.contains("命令已批准写入"), "{follow:?}");
    }

    pump_stop.cancel();
    let _ = pump.await;
    link.disconnect().await;
    ssh_fx.shutdown();
    http.stop().await;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(unix)]
    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn official_http_tool_loop_cancel_and_approve_isolation() {
        exercise_official_http_orchestrator()
            .await
            .expect("official http orchestrator fixture");
    }

    #[cfg(unix)]
    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn official_multi_step_ir_and_http_use_live_pty_and_wait_for_confirm() {
        exercise_official_multi_step()
            .await
            .expect("official multi-step fixture");
    }

    #[test]
    fn multi_step_prompt_extracts_first_echo_and_is_not_a_hidden_token() {
        use super::super::propose::{
            FIRST_DEFAULT_MULTI_STEP, MULTI_STEP_HINT, MULTI_STEP_STANDALONE,
            SECOND_FIXTURE_COMMAND, command_from_prompt, wants_multi_step_followup,
        };
        let prompt = format!("echo MOCK-ROUND6，{MULTI_STEP_HINT}");
        assert_eq!(command_from_prompt(&prompt), "echo MOCK-ROUND6");
        assert_eq!(
            command_from_prompt(&format!("echo MOCK-ROUND6；{MULTI_STEP_HINT}")),
            "echo MOCK-ROUND6"
        );
        assert_eq!(
            command_from_prompt(MULTI_STEP_STANDALONE),
            FIRST_DEFAULT_MULTI_STEP
        );
        assert!(wants_multi_step_followup(&prompt, 1));
        assert!(!wants_multi_step_followup(&prompt, 2));
        assert!(!wants_multi_step_followup("echo MOCK-ROUND6", 1));
        assert_eq!(SECOND_FIXTURE_COMMAND, "echo MOCK-ROUND8-SECOND");
        assert!(!wants_multi_step_followup("echo MOCK-ROUND6", 0));
    }

    #[test]
    fn high_risk_review_needs_second_confirm_but_is_not_rm() {
        let pending =
            propose_from_prompt("只生令: echo MOCK-HIGH-RISK-REVIEW", "tab-a", "夹具 tab-a");
        assert_eq!(
            pending.command,
            super::super::propose::HIGH_RISK_REVIEW_COMMAND
        );
        assert!(pending.dangerous);
        assert!(matches!(
            resolve_approved_write(&pending, ApprovalDecision::Approve, "tab-a"),
            ApprovalOutcome::NeedSecondConfirm
        ));
        match resolve_approved_write(&pending, ApprovalDecision::ConfirmDanger, "tab-a") {
            ApprovalOutcome::Write { bytes, .. } => {
                assert_eq!(
                    String::from_utf8_lossy(&bytes).trim(),
                    "echo MOCK-HIGH-RISK-REVIEW"
                );
            }
            other => panic!("review echo should write after second confirm, got {other:?}"),
        }
        let danger = propose_from_prompt("rm -rf /tmp/not-used", "tab-a", "夹具 tab-a");
        assert!(danger.dangerous);
        assert!(matches!(
            resolve_approved_write(&danger, ApprovalDecision::ConfirmDanger, "tab-a"),
            ApprovalOutcome::Refused { .. }
        ));
    }
}

pub fn spawn_configured_turn(
    runtime: &tokio::runtime::Handle,
    provider: Arc<dyn OfficialAiProvider>,
    model: String,
    label: String,
    prompt: String,
    session_id: String,
    target_label: String,
    request_id: RequestId,
    cancel: CancelToken,
    bridge: Arc<PtyExecBridge>,
) -> OfficialTurnEvents {
    let (tx, rx) = mpsc::channel(128);
    let slot = ApprovalSlot::new();
    let bg = slot.clone();
    runtime.spawn(async move {
        let _ = run_configured_official_turn(
            provider,
            model,
            label,
            prompt,
            session_id,
            target_label,
            request_id,
            cancel,
            tx,
            bg,
            None,
            Some(bridge),
            PTY_CAPTURE_DEFAULT_TIMEOUT,
        )
        .await;
    });
    OfficialTurnEvents { rx, slot }
}

#[cfg(test)]
mod fast_native_capture_regression {
    use super::*;
    #[tokio::test]
    async fn completed_ui_capture_before_approval_wakeup_must_not_be_rearmed() {
        let bridge=Arc::new(PtyExecBridge::new());let slot=ApprovalSlot::new();
        let (tx,mut rx)=mpsc::channel(8);let b=bridge.clone();let approve=slot.clone();
        let executor=ApprovingToolExecutor{label:"synthetic race".into(),orchestrator_cancel:Arc::new(AtomicBool::new(false)),session_id:"race-tab".into(),target_label:"local synthetic".into(),request_id:RequestId(719),event_tx:tx,slot,cancel:CancelToken::new(),sink:None,bridge:Some(bridge),capture_timeout:Duration::from_millis(100)};
        let task=tokio::spawn(async move {executor.execute("call","omni_terminal_exec",r#"{"command":"echo UNIQUE-RACE"}"#).await});
        assert!(matches!(rx.recv().await,Some(Ok(AiEvent::CommandProposed(_)))));
        b.ensure_started("race-tab",RequestId(719),"echo UNIQUE-RACE");
        b.on_pty_bytes("race-tab",b"UNIQUE-RACE\r\n",&[crate::Osc133::CommandStart,crate::Osc133::CommandEnd{exit:Some(0)}]);
        assert!(approve.submit(ApprovalDecision::Approve));
        let (text,success)=task.await.unwrap();assert!(success,"completed output erased: {text}");assert!(text.contains("UNIQUE-RACE"));assert!(text.contains("exit_code: 0"));
    }
}
