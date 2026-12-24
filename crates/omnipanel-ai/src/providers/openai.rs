use anyhow::{Result, bail};
use async_trait::async_trait;
use futures::{Stream, StreamExt};
use reqwest::Client;
use serde::{Deserialize, Serialize};
use std::pin::Pin;
use std::sync::{Arc, Mutex};

use crate::ir::{StopReason, StreamEvent};
use crate::provider::AiProvider;
use crate::types::{ChatMessage, ChatRequest, ChatResponse, ModelInfo, Role, ToolDef, Usage};

fn format_http_request_error(err: reqwest::Error, url: &str) -> anyhow::Error {
    let mut hint = String::new();
    if err.is_connect() {
        hint.push_str(
            "网络连接失败，请检查：① 本机网络 ② 设置中的代理是否已开启但不可用 ③ Base URL 是否正确",
        );
    } else if err.is_timeout() {
        hint.push_str("请求超时，请稍后重试或检查网络/代理");
    } else if err.is_request() {
        hint.push_str("请求发送失败，请检查代理设置与 API 地址");
    }
    if hint.is_empty() {
        anyhow::anyhow!("请求失败 ({url}): {err}")
    } else {
        anyhow::anyhow!("请求失败 ({url}): {err}。{hint}")
    }
}

/// OpenAI-compatible provider. Works with:
/// - OpenAI API (api.openai.com)
/// - Ollama (localhost:11434, OpenAI-compat mode)
/// - Any OpenAI-compatible endpoint
pub struct OpenAiProvider {
    name: String,
    api_key: String,
    base_url: String,
    models: Vec<ModelInfo>,
    client: Client,
}

impl OpenAiProvider {
    pub fn new(name: &str, api_key: &str, base_url: &str, models: Vec<ModelInfo>) -> Self {
        Self::with_client(name, api_key, base_url, models, None)
    }

    pub fn with_client(
        name: &str,
        api_key: &str,
        base_url: &str,
        models: Vec<ModelInfo>,
        client: Option<Client>,
    ) -> Self {
        Self {
            name: name.to_string(),
            api_key: api_key.to_string(),
            base_url: base_url.trim_end_matches('/').to_string(),
            models,
            client: client.unwrap_or_else(Client::new),
        }
    }

    async fn post_chat_completions(
        &self,
        url: &str,
        body: &OpenAiRequest,
    ) -> Result<reqwest::Response, reqwest::Error> {
        self.client
            .post(url)
            .header("Authorization", format!("Bearer {}", self.api_key))
            .header("Content-Type", "application/json")
            .json(body)
            .send()
            .await
    }

    /// 部分上游不接受 enable_thinking / reasoning_effort / stream_options，400 时去掉后重试一次。
    async fn post_chat_completions_with_thinking_fallback(
        &self,
        url: &str,
        body: &mut OpenAiRequest,
    ) -> Result<reqwest::Response> {
        let resp = self
            .post_chat_completions(url, body)
            .await
            .map_err(|e| format_http_request_error(e, url))?;

        if resp.status().is_success() || resp.status().as_u16() != 400 {
            return Ok(resp);
        }

        let can_strip = body.enable_thinking.is_some()
            || body.reasoning_effort.is_some()
            || body.stream_options.is_some();
        if !can_strip {
            return Ok(resp);
        }

        let status = resp.status();
        let err_text = resp.text().await.unwrap_or_default();
        tracing::warn!(
            target: "omni_openai",
            %status,
            error = %err_text,
            "请求被拒绝，去掉 enable_thinking/reasoning_effort/stream_options 后重试"
        );
        body.enable_thinking = None;
        body.reasoning_effort = None;
        body.stream_options = None;
        self.post_chat_completions(url, body)
            .await
            .map_err(|e| format_http_request_error(e, url))
    }
}

#[derive(Serialize)]
struct OpenAiStreamOptions {
    include_usage: bool,
}

#[derive(Serialize)]
struct OpenAiRequest {
    model: String,
    messages: Vec<OpenAiMessage>,
    #[serde(skip_serializing_if = "Option::is_none")]
    stream: Option<bool>,
    /// 流式结束时附带 usage（OpenAI / 多数兼容端支持）。
    #[serde(skip_serializing_if = "Option::is_none")]
    stream_options: Option<OpenAiStreamOptions>,
    #[serde(skip_serializing_if = "Option::is_none")]
    temperature: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    max_tokens: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    tools: Option<Vec<serde_json::Value>>,
    /// 通义 / DashScope 兼容：开启思考链。
    #[serde(skip_serializing_if = "Option::is_none")]
    enable_thinking: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    reasoning_effort: Option<String>,
}

#[derive(Serialize, Deserialize)]
struct OpenAiMessage {
    role: String,
    content: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    tool_calls: Option<Vec<serde_json::Value>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    tool_call_id: Option<String>,
}

#[derive(Deserialize)]
struct OpenAiResponse {
    choices: Vec<OpenAiChoice>,
    usage: Option<OpenAiUsage>,
}

#[derive(Deserialize)]
#[allow(dead_code)]
struct OpenAiChoice {
    message: OpenAiMessageResponse,
    finish_reason: Option<String>,
}

#[derive(Deserialize)]
#[allow(dead_code)]
struct OpenAiMessageResponse {
    role: String,
    content: Option<String>,
    tool_calls: Option<Vec<serde_json::Value>>,
}

#[derive(Deserialize)]
struct OpenAiUsage {
    prompt_tokens: u32,
    completion_tokens: u32,
}

#[derive(Deserialize)]
struct StreamChunk {
    #[serde(default)]
    choices: Vec<StreamChoice>,
    /// 开启 stream_options.include_usage 时，通常在最后一包（choices 为空）附带。
    usage: Option<OpenAiUsage>,
}

#[derive(Deserialize)]
struct StreamChoice {
    delta: StreamDelta,
    finish_reason: Option<String>,
}

#[derive(Deserialize)]
#[allow(dead_code)]
struct StreamDelta {
    role: Option<String>,
    content: Option<String>,
    /// 推理模型思考内容：DeepSeek 用 `reasoning_content`，
    /// OpenRouter/部分兼容端用 `reasoning`。
    #[serde(default)]
    reasoning_content: Option<String>,
    #[serde(default)]
    reasoning: Option<String>,
    tool_calls: Option<Vec<StreamToolCall>>,
}

#[derive(Deserialize)]
struct StreamToolCall {
    #[serde(default)]
    index: usize,
    id: Option<String>,
    function: Option<StreamFunction>,
}

#[derive(Deserialize)]
struct StreamFunction {
    name: Option<String>,
    arguments: Option<String>,
}

fn convert_messages(messages: &[ChatMessage]) -> Vec<OpenAiMessage> {
    messages
        .iter()
        .map(|m| OpenAiMessage {
            role: match m.role {
                Role::User => "user".to_string(),
                Role::Assistant => "assistant".to_string(),
                Role::System => "system".to_string(),
                Role::Tool => "tool".to_string(),
            },
            content: Some(m.content.clone()),
            tool_calls: m.tool_calls.as_ref().map(|tcs| {
                tcs.iter()
                    .map(|tc| serde_json::to_value(tc).unwrap_or_default())
                    .collect()
            }),
            tool_call_id: m.tool_call_id.clone(),
        })
        .collect()
}

fn convert_tools(tools: &[ToolDef]) -> Vec<serde_json::Value> {
    tools
        .iter()
        .map(|t| serde_json::to_value(t).unwrap_or_default())
        .collect()
}

#[async_trait]
impl AiProvider for OpenAiProvider {
    fn name(&self) -> &str {
        &self.name
    }

    fn models(&self) -> Vec<ModelInfo> {
        self.models.clone()
    }

    async fn chat(&self, request: ChatRequest) -> Result<ChatResponse> {
        let mut body = OpenAiRequest {
            model: request.model.clone(),
            messages: convert_messages(&request.messages),
            stream: Some(false),
            stream_options: None,
            temperature: request.temperature,
            max_tokens: request.max_tokens,
            tools: request.tools.as_ref().map(|t| convert_tools(t)),
            enable_thinking: request.enable_thinking,
            reasoning_effort: request.reasoning_effort.clone(),
        };

        let url = format!("{}/chat/completions", self.base_url);
        let resp = self
            .post_chat_completions_with_thinking_fallback(&url, &mut body)
            .await?;

        if !resp.status().is_success() {
            let status = resp.status();
            let text = resp.text().await.unwrap_or_default();
            bail!("OpenAI API error {}: {}", status, text);
        }

        let text = resp.text().await?;
        match serde_json::from_str::<OpenAiResponse>(&text) {
            Ok(data) => {
                let choice = data
                    .choices
                    .into_iter()
                    .next()
                    .ok_or_else(|| anyhow::anyhow!("No choices in response"))?;

                Ok(ChatResponse {
                    message: ChatMessage {
                        role: Role::Assistant,
                        content: choice.message.content.unwrap_or_default(),
                        tool_call_id: None,
                        tool_calls: None,
                        name: None,
                    },
                    usage: Usage {
                        input_tokens: data.usage.as_ref().map(|u| u.prompt_tokens).unwrap_or(0),
                        output_tokens: data
                            .usage
                            .as_ref()
                            .map(|u| u.completion_tokens)
                            .unwrap_or(0),
                    },
                })
            }
            Err(_) => {
                // 部分网关（如阿里云 MaaS）返回 {"text":"...","finish_reason":"stop"}，
                // 而非 OpenAI 的 choices[].message.content。
                if let Ok(val) = serde_json::from_str::<serde_json::Value>(&text) {
                    if let Some(msg) = extract_error_message(&val) {
                        bail!("OpenAI API error: {msg}");
                    }
                    if let Some(content) = extract_plain_text_completion(&val) {
                        return Ok(ChatResponse {
                            message: ChatMessage {
                                role: Role::Assistant,
                                content,
                                tool_call_id: None,
                                tool_calls: None,
                                name: None,
                            },
                            usage: Usage {
                                input_tokens: 0,
                                output_tokens: 0,
                            },
                        });
                    }
                }
                bail!("Unexpected OpenAI response: {text}");
            }
        }
    }

    async fn chat_stream(
        &self,
        request: ChatRequest,
    ) -> Result<Pin<Box<dyn Stream<Item = Result<StreamEvent>> + Send>>> {
        let mut body = OpenAiRequest {
            model: request.model.clone(),
            messages: convert_messages(&request.messages),
            stream: Some(true),
            stream_options: Some(OpenAiStreamOptions {
                include_usage: true,
            }),
            temperature: request.temperature,
            max_tokens: request.max_tokens,
            tools: request.tools.as_ref().map(|t| convert_tools(t)),
            enable_thinking: request.enable_thinking,
            reasoning_effort: request.reasoning_effort.clone(),
        };

        let url = format!("{}/chat/completions", self.base_url);
        let resp = self
            .post_chat_completions_with_thinking_fallback(&url, &mut body)
            .await?;

        if !resp.status().is_success() {
            let status = resp.status();
            let text = resp.text().await.unwrap_or_default();
            bail!("OpenAI API error {}: {}", status, text);
        }

        let stream = resp.bytes_stream();
        let buffer = Arc::new(Mutex::new(Vec::<u8>::new()));
        let flush_buffer = buffer.clone();
        let event_stream = stream
            .flat_map(move |chunk| {
                let events = match chunk {
                    Ok(bytes) => {
                        let mut buf = buffer.lock().unwrap();
                        buf.extend_from_slice(&bytes);
                        let mut events = Vec::new();
                        // 按字节缓冲，凑齐完整行（含换行符）后再做 UTF-8 解码：
                        // 多字节字符（中文/emoji）可能被网络分包截断，逐包 lossy 解码会损坏文本。
                        while let Some(pos) = buf.iter().position(|b| *b == b'\n') {
                            let line =
                                String::from_utf8_lossy(&buf.drain(..=pos).collect::<Vec<_>>())
                                    .into_owned();
                            parse_sse_line(line.trim(), &mut events);
                        }
                        events
                    }
                    Err(e) => vec![Err(anyhow::anyhow!("Stream error: {}", e))],
                };
                futures::stream::iter(events)
            })
            .chain(
                futures::stream::once(async move {
                    let leftover = {
                        let mut buf = flush_buffer.lock().unwrap();
                        std::mem::take(&mut *buf)
                    };
                    leftover
                })
                .flat_map(|leftover| {
                    let mut events = Vec::new();
                    let text = String::from_utf8_lossy(&leftover);
                    let trimmed = text.trim();
                    if !trimmed.is_empty() {
                        parse_sse_line(trimmed, &mut events);
                    }
                    futures::stream::iter(events)
                }),
            );

        Ok(Box::pin(event_stream))
    }
}

fn stop_reason_from_finish(reason: &str) -> StopReason {
    match reason {
        "tool_calls" | "function_call" => StopReason::ToolUse,
        "length" => StopReason::MaxTokens,
        "content_filter" => StopReason::Refusal,
        _ => StopReason::EndTurn,
    }
}

fn extract_error_message(val: &serde_json::Value) -> Option<String> {
    val.get("error")
        .and_then(|e| e.get("message"))
        .and_then(|m| m.as_str())
        .map(|s| s.to_string())
}

/// 非 OpenAI `choices` 形态：如阿里云 MaaS `{"text":"...","finish_reason":"stop"}`。
fn extract_plain_text_completion(val: &serde_json::Value) -> Option<String> {
    if val.get("choices").is_some() {
        return None;
    }
    val.get("text")
        .and_then(|t| t.as_str())
        .map(|s| s.to_string())
}

fn extract_plain_reasoning(val: &serde_json::Value) -> Option<String> {
    if val.get("choices").is_some() {
        return None;
    }
    val.get("reasoning_content")
        .or_else(|| val.get("reasoning"))
        .or_else(|| val.get("thinking"))
        .and_then(|t| t.as_str())
        .filter(|s| !s.is_empty())
        .map(|s| s.to_string())
}

/// 非流式 Chat Completions：`choices[0].message` 而不是 `delta`。
/// OpenCode Go 在没按 SSE 返回时是这种整包 JSON。
fn push_chat_completion_message(
    val: &serde_json::Value,
    events: &mut Vec<Result<StreamEvent>>,
) -> bool {
    let Some(choice) = val.get("choices").and_then(|c| c.get(0)) else {
        return false;
    };
    let Some(message) = choice.get("message") else {
        return false;
    };
    let mut pushed = false;
    if let Some(reasoning) = message
        .get("reasoning_content")
        .or_else(|| message.get("reasoning"))
        .and_then(|t| t.as_str())
        .filter(|s| !s.is_empty())
    {
        events.push(Ok(StreamEvent::ReasoningDelta {
            text: reasoning.to_string(),
        }));
        pushed = true;
    }
    if let Some(text) = message_text(message.get("content")) {
        if !text.is_empty() {
            events.push(Ok(StreamEvent::ContentDelta { text }));
            pushed = true;
        }
    }
    if let Some(calls) = message.get("tool_calls").and_then(|v| v.as_array()) {
        for call in calls {
            let name = call
                .get("function")
                .and_then(|f| f.get("name"))
                .and_then(|n| n.as_str())
                .unwrap_or("");
            if name.is_empty() {
                continue;
            }
            let id = call
                .get("id")
                .and_then(|v| v.as_str())
                .filter(|s| !s.is_empty())
                .unwrap_or("call_0");
            let arguments = call
                .get("function")
                .and_then(|f| f.get("arguments"))
                .map(json_arg_string)
                .unwrap_or_default();
            events.push(Ok(StreamEvent::ToolCall {
                id: id.to_string(),
                name: name.to_string(),
                arguments,
            }));
            pushed = true;
        }
    }
    if !pushed {
        return false;
    }
    let stop_reason = choice
        .get("finish_reason")
        .and_then(|f| f.as_str())
        .map(stop_reason_from_finish)
        .unwrap_or(StopReason::EndTurn);
    events.push(Ok(StreamEvent::Done { stop_reason }));
    true
}

fn message_text(content: Option<&serde_json::Value>) -> Option<String> {
    let content = content?;
    if let Some(text) = content.as_str() {
        return Some(text.to_string());
    }
    let parts = content.as_array()?;
    let mut out = String::new();
    for part in parts {
        if let Some(text) = part.get("text").and_then(|t| t.as_str()) {
            out.push_str(text);
        }
    }
    Some(out)
}

fn json_arg_string(value: &serde_json::Value) -> String {
    match value {
        serde_json::Value::String(text) => text.clone(),
        serde_json::Value::Null => String::new(),
        other => other.to_string(),
    }
}

fn push_plain_text_completion(
    val: &serde_json::Value,
    events: &mut Vec<Result<StreamEvent>>,
) -> bool {
    let text = extract_plain_text_completion(val);
    let reasoning = extract_plain_reasoning(val);
    if text.is_none() && reasoning.is_none() {
        return false;
    }
    if let Some(reasoning) = reasoning {
        events.push(Ok(StreamEvent::ReasoningDelta { text: reasoning }));
    }
    if let Some(text) = text {
        if !text.is_empty() {
            events.push(Ok(StreamEvent::ContentDelta { text }));
        }
    }
    let stop_reason = val
        .get("finish_reason")
        .and_then(|f| f.as_str())
        .map(stop_reason_from_finish)
        .unwrap_or(StopReason::EndTurn);
    events.push(Ok(StreamEvent::Done { stop_reason }));
    true
}

/// 解析单行流式负载（已去除首尾空白），把产生的事件追加到 `events`。
/// 支持标准 OpenAI SSE（`data: {...}`）以及无 `data:` 前缀的整段 JSON。
pub fn parse_sse_line(line: &str, events: &mut Vec<Result<StreamEvent>>) {
    if line.is_empty() {
        return;
    }

    let data = match line.strip_prefix("data:") {
        Some(rest) => {
            let data = rest.trim();
            // [DONE] 仅为终止信号；stop_reason 由 finish_reason 决定，
            // 此处不再 emit Done，避免覆盖已产生的 Done{ToolUse}。
            if data.is_empty() || data == "[DONE]" {
                return;
            }
            data
        }
        // 无 SSE 前缀：可能是网关直接返回的整段 JSON（如阿里云 MaaS）。
        None if line.starts_with('{') => line,
        None => return,
    };

    let chunk = match serde_json::from_str::<StreamChunk>(data) {
        Ok(chunk) => chunk,
        Err(err) => {
            if let Ok(val) = serde_json::from_str::<serde_json::Value>(data) {
                if let Some(msg) = extract_error_message(&val) {
                    events.push(Ok(StreamEvent::Error { message: msg }));
                    return;
                }
                if push_plain_text_completion(&val, events) {
                    return;
                }
                if push_chat_completion_message(&val, events) {
                    return;
                }
            }
            tracing::warn!(target: "omni_sse", error = %err, line = %data, "OpenAI SSE 行解析失败");
            return;
        }
    };

    // StreamChunk 反序列化成功但 choices 为空时，先吃 usage，再尝试 plain text。
    if chunk.choices.is_empty() {
        if let Some(usage) = chunk.usage.as_ref() {
            events.push(Ok(StreamEvent::Usage {
                input_tokens: usage.prompt_tokens,
                output_tokens: usage.completion_tokens,
            }));
        }
        if let Ok(val) = serde_json::from_str::<serde_json::Value>(data) {
            if push_plain_text_completion(&val, events) {
                return;
            }
        }
        return;
    }

    for choice in chunk.choices {
        let reasoning = choice
            .delta
            .reasoning_content
            .as_deref()
            .or(choice.delta.reasoning.as_deref());
        if let Some(reasoning) = reasoning {
            if !reasoning.is_empty() {
                events.push(Ok(StreamEvent::ReasoningDelta {
                    text: reasoning.to_string(),
                }));
            }
        }
        if let Some(content) = &choice.delta.content {
            if !content.is_empty() {
                events.push(Ok(StreamEvent::ContentDelta {
                    text: content.clone(),
                }));
            }
        }
        if let Some(tool_calls) = &choice.delta.tool_calls {
            for tc in tool_calls {
                if let Some(func) = &tc.function {
                    events.push(Ok(StreamEvent::ToolCall {
                        id: tc
                            .id
                            .clone()
                            .unwrap_or_else(|| format!("call_{}", tc.index)),
                        name: func.name.clone().unwrap_or_default(),
                        arguments: func.arguments.clone().unwrap_or_default(),
                    }));
                }
            }
        }
        if let Some(reason) = &choice.finish_reason {
            events.push(Ok(StreamEvent::Done {
                stop_reason: stop_reason_from_finish(reason),
            }));
        }
    }

    // 少数端点把 usage 与最后 choice 同包返回。
    if let Some(usage) = chunk.usage.as_ref() {
        events.push(Ok(StreamEvent::Usage {
            input_tokens: usage.prompt_tokens,
            output_tokens: usage.completion_tokens,
        }));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_aliyun_maas_plain_json() {
        let mut events = Vec::new();
        parse_sse_line(
            r#"{"finish_reason":"stop","text":"你好，有什么可以帮你的"}"#,
            &mut events,
        );
        assert_eq!(events.len(), 2);
        match &events[0] {
            Ok(StreamEvent::ContentDelta { text }) => {
                assert_eq!(text, "你好，有什么可以帮你的");
            }
            other => panic!("expected ContentDelta, got {other:?}"),
        }
        match &events[1] {
            Ok(StreamEvent::Done {
                stop_reason: StopReason::EndTurn,
            }) => {}
            other => panic!("expected Done EndTurn, got {other:?}"),
        }
    }

    #[test]
    fn parse_nonstream_chat_completion_keeps_tools() {
        let mut events = Vec::new();
        parse_sse_line(
            r#"{"choices":[{"message":{"role":"assistant","content":"先查一下","tool_calls":[{"id":"call_1","type":"function","function":{"name":"omni_plan_create","arguments":"{\"title\":\"t\"}"}}]},"finish_reason":"tool_calls"}]}"#,
            &mut events,
        );
        assert!(events.iter().any(|event| matches!(
            event,
            Ok(StreamEvent::ContentDelta { text }) if text == "先查一下"
        )));
        assert!(events.iter().any(|event| matches!(
            event,
            Ok(StreamEvent::ToolCall { name, .. }) if name == "omni_plan_create"
        )));
        assert!(events.iter().any(|event| matches!(
            event,
            Ok(StreamEvent::Done {
                stop_reason: StopReason::ToolUse
            })
        )));
    }

    #[test]
    fn parse_openai_sse_still_works() {
        let mut events = Vec::new();
        parse_sse_line(
            r#"data: {"choices":[{"delta":{"content":"hi"},"finish_reason":null}]}"#,
            &mut events,
        );
        assert_eq!(events.len(), 1);
        match &events[0] {
            Ok(StreamEvent::ContentDelta { text }) => assert_eq!(text, "hi"),
            other => panic!("expected ContentDelta, got {other:?}"),
        }
    }

    #[test]
    fn parse_openai_sse_reasoning_with_null_content() {
        let mut events = Vec::new();
        parse_sse_line(
            r#"data: {"choices":[{"delta":{"content":null,"reasoning_content":"先想一步"},"finish_reason":null}]}"#,
            &mut events,
        );
        assert_eq!(events.len(), 1);
        match &events[0] {
            Ok(StreamEvent::ReasoningDelta { text }) => assert_eq!(text, "先想一步"),
            other => panic!("expected ReasoningDelta, got {other:?}"),
        }
    }

    #[test]
    fn parse_aliyun_maas_plain_json_with_reasoning() {
        let mut events = Vec::new();
        parse_sse_line(
            r#"{"finish_reason":"stop","reasoning_content":"思考","text":"答案"}"#,
            &mut events,
        );
        assert_eq!(events.len(), 3);
        match &events[0] {
            Ok(StreamEvent::ReasoningDelta { text }) => assert_eq!(text, "思考"),
            other => panic!("expected ReasoningDelta, got {other:?}"),
        }
        match &events[1] {
            Ok(StreamEvent::ContentDelta { text }) => assert_eq!(text, "答案"),
            other => panic!("expected ContentDelta, got {other:?}"),
        }
    }

    #[test]
    fn parse_openai_sse_usage_chunk() {
        let mut events = Vec::new();
        parse_sse_line(
            r#"data: {"choices":[],"usage":{"prompt_tokens":120,"completion_tokens":45}}"#,
            &mut events,
        );
        assert_eq!(events.len(), 1);
        match &events[0] {
            Ok(StreamEvent::Usage {
                input_tokens,
                output_tokens,
            }) => {
                assert_eq!(*input_tokens, 120);
                assert_eq!(*output_tokens, 45);
            }
            other => panic!("expected Usage, got {other:?}"),
        }
    }
}
