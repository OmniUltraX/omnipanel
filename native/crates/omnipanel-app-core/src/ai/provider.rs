use super::sse::{SseItem, SseParser, HTTP_FIXTURE_LABEL, HTTP_FIXTURE_MODEL, HTTP_FIXTURE_TOKEN};
use super::types::{AiError, AiEvent, ProviderStatus, StreamSession};
use crate::table::CancelToken;
use async_trait::async_trait;
use futures_util::StreamExt;
use std::collections::HashSet;
use std::sync::{Arc, Mutex};
use std::time::Duration;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AiProviderKind {
    Unconfigured,
    LabeledMock,
    /// Real HTTP adapter is present but stays idle without an isolated key.
    OpenAiCompatible,
    /// Loopback SSE fixture. Clearly labeled; not a real model.
    LabeledHttpFixture,
}

#[async_trait]
pub trait AiProvider: Send + Sync {
    fn kind(&self) -> AiProviderKind;
    fn status(&self) -> ProviderStatus;

    async fn start(&self, session: StreamSession) -> Result<Vec<AiEvent>, AiError>;

    fn cancel(&self, session_id: &str);

    /// Streaming entry used by the orchestrator. Default collects `start`.
    async fn stream(
        &self,
        session: StreamSession,
        cancel: CancelToken,
    ) -> Result<Vec<AiEvent>, AiError> {
        if cancel.is_cancelled() {
            return Ok(vec![AiEvent::Cancelled {
                session_id: session.session_id,
            }]);
        }
        self.start(session).await
    }

    async fn collect_all(&self, session: StreamSession) -> Result<Vec<AiEvent>, AiError> {
        self.start(session).await
    }
}

/// Default when no isolated, user-authorized key is available.
#[derive(Debug, Default, Clone)]
pub struct UnconfiguredProvider;

#[async_trait]
impl AiProvider for UnconfiguredProvider {
    fn kind(&self) -> AiProviderKind {
        AiProviderKind::Unconfigured
    }

    fn status(&self) -> ProviderStatus {
        ProviderStatus::Unconfigured
    }

    async fn start(&self, _session: StreamSession) -> Result<Vec<AiEvent>, AiError> {
        Err(AiError::Unconfigured {
            message: "AI 未配置：本副本不会从正式 ~/.omnipd 或官方钥匙串读取密钥，也不会把 token 写进代码。配置入口位于隔离目录；在提供可安全使用的密钥之前，真实云调用不会发生。终端和数据库功能可继续使用。".into(),
        })
    }

    fn cancel(&self, _session_id: &str) {}
}

/// OpenAI-compatible HTTP adapter. Cloud calls stay disabled without an
/// isolated, user-authorized key. The labeled loopback fixture constructor
/// is the only path that performs HTTP, and only against 127.0.0.1 / localhost.
#[derive(Debug, Clone)]
pub struct OpenAiCompatibleAdapter {
    pub base_url: Option<String>,
    pub model: Option<String>,
    has_key: bool,
    is_http_fixture: bool,
    cancelled: Arc<Mutex<HashSet<String>>>,
}

impl OpenAiCompatibleAdapter {
    pub fn unconfigured() -> Self {
        Self {
            base_url: None,
            model: None,
            has_key: false,
            is_http_fixture: false,
            cancelled: Arc::new(Mutex::new(HashSet::new())),
        }
    }

    /// Keys must come from the isolated vault path after the vault skill and
    /// explicit authorization. This constructor only records whether a key was
    /// supplied; it never logs or stores the secret, and does not open a socket.
    pub fn from_isolated_key(base_url: String, model: String, key_present: bool) -> Self {
        Self {
            base_url: Some(base_url),
            model: Some(model),
            has_key: key_present,
            is_http_fixture: false,
            cancelled: Arc::new(Mutex::new(HashSet::new())),
        }
    }

    /// Bind this adapter to a labeled loopback SSE fixture. Refuses non-loopback
    /// URLs so this path cannot silently become a cloud call.
    pub fn labeled_loopback_fixture(base_url: String) -> Result<Self, AiError> {
        if !is_loopback_base(&base_url) {
            return Err(AiError::Failed(
                "HTTP fixture adapter only accepts 127.0.0.1 / localhost / ::1".into(),
            ));
        }
        Ok(Self {
            base_url: Some(base_url.trim_end_matches('/').to_string()),
            model: Some(HTTP_FIXTURE_MODEL.into()),
            has_key: true,
            is_http_fixture: true,
            cancelled: Arc::new(Mutex::new(HashSet::new())),
        })
    }

    pub fn is_ready(&self) -> bool {
        self.has_key && self.base_url.is_some() && self.model.is_some()
    }

    pub fn is_http_fixture(&self) -> bool {
        self.is_http_fixture
    }

    fn is_cancelled(&self, id: &str) -> bool {
        self.cancelled
            .lock()
            .map(|g| g.contains(id))
            .unwrap_or(false)
    }

    async fn stream_http(
        &self,
        session: StreamSession,
        cancel: CancelToken,
    ) -> Result<Vec<AiEvent>, AiError> {
        if !self.is_http_fixture {
            return Err(AiError::Failed(
                "真实云适配器已编译，但本轮没有可安全使用的隔离密钥，未发起网络调用。".into(),
            ));
        }
        let base = self
            .base_url
            .clone()
            .ok_or_else(|| AiError::Failed("HTTP fixture missing base_url".into()))?;
        if !is_loopback_base(&base) {
            return Err(AiError::Failed(
                "refusing non-loopback HTTP fixture URL".into(),
            ));
        }
        let url = format!("{}/v1/chat/completions", base.trim_end_matches('/'));
        let model = self
            .model
            .clone()
            .unwrap_or_else(|| HTTP_FIXTURE_MODEL.to_string());
        let body = serde_json::json!({
            "model": model,
            "stream": true,
            "messages": [
                {"role": "user", "content": session.prompt}
            ]
        });
        let client = reqwest::Client::builder()
            .no_proxy()
            .connect_timeout(Duration::from_secs(2))
            .timeout(Duration::from_secs(15))
            .build()
            .map_err(|e| AiError::Failed(e.to_string()))?;
        let resp = client
            .post(&url)
            .bearer_auth(HTTP_FIXTURE_TOKEN)
            .header("X-Omnipanel-Fixture", "local-http-stream-not-a-real-model")
            .json(&body)
            .send()
            .await
            .map_err(|e| AiError::Failed(format!("fixture HTTP error: {e}")))?;
        if !resp.status().is_success() {
            let status = resp.status();
            let text = resp.text().await.unwrap_or_default();
            return Err(AiError::Failed(format!("fixture HTTP {status}: {text}")));
        }
        let mut parser = SseParser::new(&session.session_id);
        let mut evs = vec![AiEvent::Notice {
            text: HTTP_FIXTURE_LABEL.into(),
        }];
        let mut stream = resp.bytes_stream();
        loop {
            if cancel.is_cancelled() || self.is_cancelled(&session.session_id) {
                evs.push(AiEvent::Cancelled {
                    session_id: session.session_id.clone(),
                });
                break;
            }
            let next = tokio::time::timeout(Duration::from_millis(250), stream.next()).await;
            match next {
                Err(_) => {
                    if cancel.is_cancelled() || self.is_cancelled(&session.session_id) {
                        evs.push(AiEvent::Cancelled {
                            session_id: session.session_id.clone(),
                        });
                        break;
                    }
                    continue;
                }
                Ok(None) => break,
                Ok(Some(Err(err))) => {
                    if cancel.is_cancelled() || self.is_cancelled(&session.session_id) {
                        evs.push(AiEvent::Cancelled {
                            session_id: session.session_id.clone(),
                        });
                    } else {
                        evs.push(AiEvent::Failed {
                            session_id: session.session_id.clone(),
                            message: format!("fixture stream error: {err}"),
                        });
                    }
                    break;
                }
                Ok(Some(Ok(bytes))) => {
                    let chunk = String::from_utf8_lossy(&bytes);
                    for item in parser.push(&chunk) {
                        match item {
                            SseItem::Event(ev) => evs.push(ev),
                            SseItem::Done => evs.push(AiEvent::Done {
                                session_id: session.session_id.clone(),
                            }),
                            SseItem::Error(message) => evs.push(AiEvent::Failed {
                                session_id: session.session_id.clone(),
                                message,
                            }),
                        }
                    }
                    if evs.iter().any(|e| {
                        matches!(
                            e,
                            AiEvent::Done { .. }
                                | AiEvent::Failed { .. }
                                | AiEvent::Cancelled { .. }
                        )
                    }) {
                        break;
                    }
                }
            }
        }
        Ok(evs)
    }
}

fn is_loopback_base(url: &str) -> bool {
    let Ok(parsed) = reqwest::Url::parse(url) else {
        return false;
    };
    match parsed.host_str() {
        Some("127.0.0.1") | Some("localhost") | Some("::1") => true,
        _ => false,
    }
}

#[async_trait]
impl AiProvider for OpenAiCompatibleAdapter {
    fn kind(&self) -> AiProviderKind {
        if self.is_http_fixture {
            AiProviderKind::LabeledHttpFixture
        } else {
            AiProviderKind::OpenAiCompatible
        }
    }

    fn status(&self) -> ProviderStatus {
        if self.is_http_fixture {
            ProviderStatus::LabeledMock {
                label: HTTP_FIXTURE_LABEL,
            }
        } else if self.is_ready() {
            ProviderStatus::Ready {
                backend: "openai-compatible".into(),
            }
        } else {
            ProviderStatus::Unconfigured
        }
    }

    async fn start(&self, session: StreamSession) -> Result<Vec<AiEvent>, AiError> {
        self.stream(session, CancelToken::new()).await
    }

    async fn stream(
        &self,
        session: StreamSession,
        cancel: CancelToken,
    ) -> Result<Vec<AiEvent>, AiError> {
        if !self.is_http_fixture {
            if !self.is_ready() {
                return UnconfiguredProvider.start(session).await;
            }
            return Err(AiError::Failed(
                "真实云适配器已编译，但本轮没有可安全使用的隔离密钥，未发起网络调用。".into(),
            ));
        }
        self.stream_http(session, cancel).await
    }

    fn cancel(&self, session_id: &str) {
        if let Ok(mut g) = self.cancelled.lock() {
            g.insert(session_id.to_string());
        }
    }
}
