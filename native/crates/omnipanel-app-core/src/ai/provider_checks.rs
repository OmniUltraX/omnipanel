//! Exact-artifact production provider protocol check. Only our generated
//! loopback synthetic HTTP/SSE server, never an external provider/model API.
use super::{
    configured::ProviderConfig,
    official_loop::{official_terminal_tool, spawn_configured_turn},
    protocol_fixture::{PUBLIC_TOKEN, ProtocolFixture},
};
use crate::{NativePaths, pty_capture::PtyExecBridge, table::CancelToken, task::RequestId};
use futures_util::StreamExt;
use omnipanel_ai::types::{ChatMessage, ChatRequest, Role};
fn request(model: &str) -> ChatRequest {
    ChatRequest {
        model: model.into(),
        messages: vec![ChatMessage {
            role: Role::User,
            content: "PUBLIC protocol check, not intelligence acceptance".into(),
            tool_call_id: None,
            tool_calls: None,
            name: None,
        }],
        stream: true,
        tools: Some(vec![official_terminal_tool()]),
        temperature: None,
        max_tokens: Some(128),
        enable_thinking: None,
        reasoning_effort: None,
    }
}
pub async fn exercise_provider(paths: NativePaths) -> anyhow::Result<String> {
    use anyhow::{ensure, Context};
    let fixture = ProtocolFixture::spawn().await.context("stage=fixture-bind")?;
    let config = ProviderConfig {
        endpoint: fixture.endpoint.clone(),
        model: "public-text".into(),
        timeout_seconds: 1,
        ..Default::default()
    };
    config.save(&paths.root).map_err(anyhow::Error::msg).context("stage=config-save")?;
    ensure!(ProviderConfig::load(&paths.root).map_err(anyhow::Error::msg)? == config);
    ensure!(config.backend("").is_err());
    ensure!(
        fixture.requests.lock().unwrap().is_empty(),
        "config and model selection must never probe network"
    );
    let backend = config.backend(PUBLIC_TOKEN).map_err(anyhow::Error::msg)?;
    let events = backend
        .chat_stream(request("public-text"))
        .await.context("stage=text-request")?
        .collect::<Vec<_>>()
        .await;
    let stream_errors = events.iter().filter_map(|event| event.as_ref().err())
        .map(ToString::to_string).collect::<Vec<_>>();
    ensure!(stream_errors.is_empty(), "stage=text-stream: {}", stream_errors.join("; "));
    let text = events
        .iter()
        .filter_map(|e| match e {
            Ok(omnipanel_ai::StreamEvent::ContentDelta { text }) => Some(text.as_str()),
            _ => None,
        })
        .collect::<String>();
    ensure!(
        text.contains("PUBLIC真实HTTP片段甲🙂") && text.contains("PUBLIC流式片段乙"),
        "stage=text-utf8: fragmented stream did not retain both expected synthetic pieces"
    );
    {
        let r = fixture.requests.lock().unwrap();
        ensure!(r.len() == 1 && r[0].authorization == format!("Bearer {PUBLIC_TOKEN}"));
        ensure!(r[0].path == "/v1/chat/completions");
        ensure!(r[0].body["model"] == "public-text" && r[0].body["stream"] == true);
        ensure!(r[0].body["tools"][0]["function"]["name"] == "omni_terminal_exec");
        ensure!(!r[0].body.to_string().contains(PUBLIC_TOKEN));
    }
    let mut errors = Vec::new();
    for (model, expected) in [
        ("public-401", "401"),
        ("public-drop", "断流"),
        ("public-timeout", "超时"),
    ] {
        let result = match backend.chat_stream(request(model)).await {
            Err(e) => e.to_string(),
            Ok(stream) => stream
                .collect::<Vec<_>>()
                .await
                .into_iter()
                .find_map(|e| e.err().map(|e| e.to_string()))
                .unwrap_or_default(),
        };
        ensure!(
            result.contains(expected),
            "stage=error-contract model={model} expected={expected} sanitized_result={result}"
        );
        ensure!(
            !result.is_empty(),
            "{model} must not become successful mock answer"
        );
        ensure!(!result.contains(PUBLIC_TOKEN) && !result.contains("Bearer"));
        errors.push(result);
    }
    let cancel = CancelToken::new();
    let mut turn = spawn_configured_turn(
        &tokio::runtime::Handle::current(),
        backend,
        "public-late".into(),
        "PUBLIC synthetic loopback protocol; NOT AI".into(),
        "PUBLIC late cancellation".into(),
        "public-session".into(),
        "public-local".into(),
        RequestId(991),
        cancel.clone(),
        std::sync::Arc::new(PtyExecBridge::new()),
    );
    tokio::time::sleep(std::time::Duration::from_millis(60)).await;
    cancel.cancel();
    let mut late_content = false;
    while let Some(e) =
        tokio::time::timeout(std::time::Duration::from_secs(2), turn.rx.recv()).await?
    {
        if matches!(
            e,
            Ok(super::AiEvent::TextDelta { .. }) | Ok(super::AiEvent::CommandProposed(_))
        ) {
            late_content = true;
        }
    }
    ensure!(
        !late_content,
        "cancelled request must not publish late response/proposal"
    );
    let stored = std::fs::read_to_string(paths.root.join("ai-provider.json"))?;
    ensure!(!stored.contains(PUBLIC_TOKEN) && !stored.contains("api_key"));
    Ok(serde_json::to_string_pretty(
        &serde_json::json!({"identity":"synthetic loopback protocol server, not AI intelligence acceptance","client":"extracted official OpenAiProvider, real HTTP headers/body/model/SSE, no internal mock fallback","fragmented_utf8_stream":true,"tool_schema":true,"config_no_request_key_not_persisted":true,"http401_interruption_timeout_redacted":errors,"cancel_no_late_content_or_tool":true,"pty_and_per_tool_approval":"separate actual NativeApp GPUI test with real LocalPTY, actual approval and second cancel","external_requests":0}),
    )?)
}
#[cfg(test)]
mod tests {
    #[tokio::test]
    async fn actual_provider_protocol_config_errors_and_cancellation() {
        let d = tempfile::tempdir().unwrap();
        super::exercise_provider(crate::NativePaths::new(d.path().into()))
            .await
            .unwrap();
    }
}
