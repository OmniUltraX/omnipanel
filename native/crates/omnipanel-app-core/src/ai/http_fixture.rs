//! Loopback HTTP/1.1 SSE fixture. Clearly labeled; not a real model.
//! Binds 127.0.0.1 only. Accepts only the fixture token, never a cloud key.

use std::time::Duration;

use anyhow::{bail, Context, Result};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;
use tokio::task::JoinHandle;

use super::propose::{command_from_prompt, wants_multi_step_followup, SECOND_FIXTURE_COMMAND};
use super::sse::{HTTP_FIXTURE_LABEL, HTTP_FIXTURE_TOKEN};
use crate::table::CancelToken;

pub struct LabeledHttpFixture {
    pub port: u16,
    pub base_url: String,
    shutdown: CancelToken,
    join: JoinHandle<()>,
}

impl LabeledHttpFixture {
    pub async fn start() -> Result<Self> {
        let listener = TcpListener::bind("127.0.0.1:0").await?;
        let port = listener.local_addr()?.port();
        let shutdown = CancelToken::new();
        let flag = shutdown.clone();
        let join = tokio::spawn(async move {
            loop {
                if flag.is_cancelled() {
                    break;
                }
                let accept =
                    tokio::time::timeout(Duration::from_millis(100), listener.accept()).await;
                let Ok(Ok((mut socket, _))) = accept else {
                    continue;
                };
                let mode_flag = flag.clone();
                tokio::spawn(async move {
                    if let Err(err) = handle_client(&mut socket, &mode_flag).await {
                        tracing::debug!("http fixture client: {err:#}");
                    }
                });
            }
        });
        Ok(Self {
            port,
            base_url: format!("http://127.0.0.1:{port}"),
            shutdown,
            join,
        })
    }

    pub fn label() -> &'static str {
        HTTP_FIXTURE_LABEL
    }

    pub async fn stop(self) {
        self.shutdown.cancel();
        let _ = self.join.await;
    }
}

async fn handle_client(socket: &mut tokio::net::TcpStream, shutdown: &CancelToken) -> Result<()> {
    let mut buf = Vec::new();
    let mut tmp = [0u8; 1024];
    let header_end;
    loop {
        if shutdown.is_cancelled() {
            return Ok(());
        }
        let n = tokio::time::timeout(Duration::from_secs(2), socket.read(&mut tmp))
            .await
            .context("read headers")??;
        if n == 0 {
            return Ok(());
        }
        buf.extend_from_slice(&tmp[..n]);
        if let Some(pos) = find_double_crlf(&buf) {
            header_end = pos;
            break;
        }
        if buf.len() > 64 * 1024 {
            bail!("request too large");
        }
    }
    let header_text = String::from_utf8_lossy(&buf[..header_end]).to_string();
    let content_len = content_length(&header_text).unwrap_or(0);
    while buf.len() < header_end + content_len {
        let n = socket.read(&mut tmp).await?;
        if n == 0 {
            break;
        }
        buf.extend_from_slice(&tmp[..n]);
    }
    let body = String::from_utf8_lossy(
        &buf[header_end..header_end + content_len.min(buf.len() - header_end)],
    )
    .to_string();

    if !header_text.contains("/v1/chat/completions") {
        write_plain(socket, 404, "not found").await?;
        return Ok(());
    }
    if !header_text.contains(&format!("Bearer {HTTP_FIXTURE_TOKEN}")) {
        write_plain(socket, 401, "fixture token required（不是真实模型）").await?;
        return Ok(());
    }

    let prompt = extract_prompt(&body).unwrap_or_default();
    if prompt.contains("FIXTURE-ERROR") {
        let payload = r#"data: {"error":{"message":"fixture induced error（不是真实模型）"}}"#;
        write_sse(socket, &[payload.to_string()], Duration::ZERO, shutdown).await?;
        return Ok(());
    }
    let delay = if prompt.contains("FIXTURE-SLOW") {
        Duration::from_millis(180)
    } else {
        Duration::from_millis(8)
    };
    let chunks = if request_has_tool_result(&body) {
        fixture_tool_followup_events(&body, &prompt)
    } else if request_asks_for_tools(&body) || prompt.contains("FIXTURE-TOOL-CALL") {
        fixture_tool_call_events(&prompt)
    } else {
        fixture_events(&prompt)
    };
    write_sse(socket, &chunks, delay, shutdown).await?;
    Ok(())
}

fn fixture_events(prompt: &str) -> Vec<String> {
    let mut evs = vec![
        format!(
            r#"data: {{"choices":[{{"delta":{{"content":"[{HTTP_FIXTURE_LABEL}]\n"}},"finish_reason":null}}]}}"#
        ),
        r#"data: {"choices":[{"delta":{"reasoning_content":"夹具思考（不是真实模型）"},"finish_reason":null}]}"#.to_string(),
        r#"data: {"choices":[{"delta":{"content":"hello "},"finish_reason":null}]}"#.to_string(),
        r#"data: {"choices":[{"delta":{"content":"world"},"finish_reason":null}]}"#.to_string(),
    ];
    if let Some(echo) = extract_echo(prompt) {
        evs.push(format!(
            r#"data: {{"choices":[{{"delta":{{"content":"\n建议命令 echo {echo}（需确认，不会自动执行）"}},"finish_reason":null}}]}}"#
        ));
    }
    evs.push("data: [DONE]".into());
    evs
}

fn request_has_tool_result(body: &str) -> bool {
    let Ok(value) = serde_json::from_str::<serde_json::Value>(body) else {
        return false;
    };
    value
        .get("messages")
        .and_then(|m| m.as_array())
        .map(|msgs| {
            msgs.iter()
                .any(|m| m.get("role").and_then(|r| r.as_str()) == Some("tool"))
        })
        .unwrap_or(false)
}

fn request_asks_for_tools(body: &str) -> bool {
    let Ok(value) = serde_json::from_str::<serde_json::Value>(body) else {
        return false;
    };
    value
        .get("tools")
        .and_then(|t| t.as_array())
        .map(|t| !t.is_empty())
        .unwrap_or(false)
}

fn fixture_tool_call_events(prompt: &str) -> Vec<String> {
    let command = command_from_prompt(prompt);
    let args = serde_json::json!({ "command": command }).to_string();
    let tool_chunk = serde_json::json!({
        "choices": [{
            "delta": {
                "tool_calls": [{
                    "index": 0,
                    "id": "call_fixture",
                    "type": "function",
                    "function": {
                        "name": "omni_terminal_exec",
                        "arguments": args
                    }
                }]
            },
            "finish_reason": serde_json::Value::Null
        }]
    });
    vec![
        format!(
            r#"data: {{"choices":[{{"delta":{{"reasoning_content":"夹具思考：官方 tool-call（不是真实模型）"}},"finish_reason":null}}]}}"#
        ),
        format!(
            r#"data: {{"choices":[{{"delta":{{"content":"[{HTTP_FIXTURE_LABEL}]\n"}},"finish_reason":null}}]}}"#
        ),
        format!("data: {tool_chunk}"),
        r#"data: {"choices":[{"delta":{},"finish_reason":"tool_calls"}]}"#.to_string(),
        "data: [DONE]".into(),
    ]
}

fn extract_tool_contents(body: &str) -> Vec<String> {
    let Ok(value) = serde_json::from_str::<serde_json::Value>(body) else {
        return Vec::new();
    };
    value
        .get("messages")
        .and_then(|m| m.as_array())
        .map(|msgs| {
            msgs.iter()
                .filter(|m| m.get("role").and_then(|r| r.as_str()) == Some("tool"))
                .filter_map(|m| {
                    m.get("content")
                        .and_then(|c| c.as_str())
                        .map(|s| s.to_string())
                })
                .collect()
        })
        .unwrap_or_default()
}

fn fixture_tool_followup_events(body: &str, prompt: &str) -> Vec<String> {
    let tools = extract_tool_contents(body);
    let last = tools.last().cloned().unwrap_or_default();
    let want_second = wants_multi_step_followup(&extract_all_user_text(body), tools.len());
    if want_second {
        let args = serde_json::json!({ "command": SECOND_FIXTURE_COMMAND }).to_string();
        let tool_chunk = serde_json::json!({
            "choices": [{
                "delta": {
                    "tool_calls": [{
                        "index": 0,
                        "id": "call_fixture_2",
                        "type": "function",
                        "function": {
                            "name": "omni_terminal_exec",
                            "arguments": args
                        }
                    }]
                },
                "finish_reason": serde_json::Value::Null
            }]
        });
        return vec![
            format!(
                r#"data: {{"choices":[{{"delta":{{"content":"[{HTTP_FIXTURE_LABEL}] 将再提议一条命令，仍需确认，不会自动执行。"}},"finish_reason":null}}]}}"#
            ),
            format!("data: {tool_chunk}"),
            r#"data: {"choices":[{"delta":{},"finish_reason":"tool_calls"}]}"#.to_string(),
            "data: [DONE]".into(),
        ];
    }
    let mid = last.chars().count().saturating_div(2).max(1);
    let (a, b): (String, String) = {
        let mut first = String::new();
        let mut second = String::new();
        for (i, ch) in last.chars().enumerate() {
            if i < mid {
                first.push(ch);
            } else {
                second.push(ch);
            }
        }
        (first, second)
    };
    vec![
        format!(
            r#"data: {{"choices":[{{"delta":{{"content":"已消费工具结果（{HTTP_FIXTURE_LABEL}）\n"}},"finish_reason":null}}]}}"#
        ),
        format!(
            r#"data: {{"choices":[{{"delta":{{"content":{}}},"finish_reason":null}}]}}"#,
            serde_json::Value::String(a)
        ),
        format!(
            r#"data: {{"choices":[{{"delta":{{"content":{}}},"finish_reason":null}}]}}"#,
            serde_json::Value::String(b)
        ),
        r#"data: {"choices":[{"delta":{},"finish_reason":"stop"}]}"#.to_string(),
        "data: [DONE]".into(),
    ]
}

fn extract_echo(prompt: &str) -> Option<String> {
    let lower = prompt.to_ascii_lowercase();
    let idx = lower.find("echo ")?;
    let rest = prompt[idx + 5..].trim();
    let token = rest
        .split_whitespace()
        .next()
        .unwrap_or("")
        .trim_matches(|c: char| c == '"' || c == '\'' || c == '。' || c == '，');
    if token.is_empty() {
        None
    } else {
        Some(token.to_string())
    }
}

fn extract_all_user_text(body: &str) -> String {
    let Ok(value) = serde_json::from_str::<serde_json::Value>(body) else {
        return String::new();
    };
    value
        .get("messages")
        .and_then(|m| m.as_array())
        .map(|msgs| {
            msgs.iter()
                .filter(|m| m.get("role").and_then(|r| r.as_str()) == Some("user"))
                .filter_map(|m| m.get("content").and_then(|c| c.as_str()))
                .collect::<Vec<_>>()
                .join("\n")
        })
        .unwrap_or_default()
}

fn extract_prompt(body: &str) -> Option<String> {
    let value: serde_json::Value = serde_json::from_str(body).ok()?;
    let messages = value.get("messages")?.as_array()?;
    for msg in messages.iter().rev() {
        if msg.get("role").and_then(|v| v.as_str()) == Some("user") {
            return msg.get("content")?.as_str().map(|s| s.to_string());
        }
    }
    None
}

fn content_length(headers: &str) -> Option<usize> {
    for line in headers.lines() {
        let lower = line.to_ascii_lowercase();
        if let Some(rest) = lower.strip_prefix("content-length:") {
            return rest.trim().parse().ok();
        }
    }
    None
}

fn find_double_crlf(buf: &[u8]) -> Option<usize> {
    buf.windows(4)
        .position(|w| w == b"\r\n\r\n")
        .map(|i| i + 4)
        .or_else(|| buf.windows(2).position(|w| w == b"\n\n").map(|i| i + 2))
}

async fn write_plain(socket: &mut tokio::net::TcpStream, status: u16, body: &str) -> Result<()> {
    let reason = match status {
        401 => "Unauthorized",
        404 => "Not Found",
        _ => "OK",
    };
    let resp = format!(
        "HTTP/1.1 {status} {reason}\r\nContent-Type: text/plain; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\nX-Omnipanel-Fixture: local-http-stream-not-a-real-model\r\n\r\n{body}",
        body.len()
    );
    socket.write_all(resp.as_bytes()).await?;
    socket.flush().await?;
    Ok(())
}

async fn write_sse(
    socket: &mut tokio::net::TcpStream,
    events: &[String],
    delay: Duration,
    shutdown: &CancelToken,
) -> Result<()> {
    let header = "HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nCache-Control: no-cache\r\nConnection: close\r\nX-Omnipanel-Fixture: local-http-stream-not-a-real-model\r\n\r\n";
    socket.write_all(header.as_bytes()).await?;
    socket.flush().await?;
    for ev in events {
        if shutdown.is_cancelled() {
            break;
        }
        if delay > Duration::ZERO {
            tokio::time::sleep(delay).await;
        }
        // If the client cancelled, the write fails and we stop producing chunks.
        socket.write_all(format!("{ev}\n\n").as_bytes()).await?;
        socket.flush().await?;
    }
    Ok(())
}
