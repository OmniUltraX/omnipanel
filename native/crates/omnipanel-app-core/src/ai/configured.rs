//! Native explicit OpenAI-compatible configuration. No discovery, network probe,
//! secret persistence, keyring or production configuration import.
use futures_util::{Stream, StreamExt};
use omnipanel_ai::providers::openai::OpenAiProvider;
use omnipanel_ai::{
    StreamEvent,
    provider::AiProvider,
    types::{ChatRequest, ChatResponse, ModelInfo},
};
use serde::{Deserialize, Serialize};
use std::{path::Path, pin::Pin, sync::Arc, time::Duration};
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default, deny_unknown_fields)]
pub struct ProviderConfig {
    pub provider: String,
    pub endpoint: String,
    pub model: String,
    pub timeout_seconds: u64,
}
impl Default for ProviderConfig {
    fn default() -> Self {
        Self {
            provider: "openai-compatible".into(),
            endpoint: "https://api.openai.com/v1".into(),
            model: String::new(),
            timeout_seconds: 30,
        }
    }
}
impl ProviderConfig {
    pub fn validate(&self) -> Result<(), String> {
        if self.provider != "openai-compatible" {
            return Err("当前只迁移OpenAI-compatible；其他provider未接线".into());
        }
        if self.endpoint.len() > 2048 || self.endpoint.chars().any(char::is_control) {
            return Err("Endpoint过长或含控制字符".into());
        }
        let u = reqwest::Url::parse(&self.endpoint)
            .map_err(|_| "Endpoint须为有效HTTP(S) base URL（含/v1），不是完整/chat/completions")?;
        if !u.username().is_empty()
            || u.password().is_some()
            || u.query().is_some()
            || u.fragment().is_some()
        {
            return Err("Endpoint禁止用户名、密码、query或fragment；key只能填masked字段".into());
        }
        let local = u
            .host_str()
            .and_then(|h| h.parse::<std::net::IpAddr>().ok())
            .is_some_and(|i| i.is_loopback());
        if !(u.scheme() == "https" || u.scheme() == "http" && local) || u.host_str().is_none() {
            return Err("远端Endpoint必须HTTPS；仅loopback IP允许HTTP".into());
        }
        if self.endpoint.ends_with("/chat/completions") {
            return Err("请填base URL，不含/chat/completions".into());
        }
        if self.model.trim().is_empty()
            || self.model.len() > 128
            || self.model.chars().any(char::is_control)
        {
            return Err("Model为非空非secret标识（最多128字节），不自动获取外网模型列表".into());
        }
        if !(1..=120).contains(&self.timeout_seconds) {
            return Err("超时范围1–120秒".into());
        }
        Ok(())
    }
    pub fn load(root: &Path) -> Result<Self, String> {
        let p = root.join("ai-provider.json");
        if !p.exists() {
            return Ok(Self::default());
        }
        let data = std::fs::read(p).map_err(|_| "Provider设置读取失败")?;
        if data.len() > 16384 {
            return Err("Provider设置超过16KiB".into());
        }
        let s: Self = serde_json::from_slice(&data).map_err(|_| "Provider非secret设置格式错误")?;
        s.validate()?;
        Ok(s)
    }
    pub fn save(&self, root: &Path) -> Result<(), String> {
        self.validate()?;
        std::fs::create_dir_all(root).map_err(|e| format!("无法创建native设置目录 kind={:?} os={:?}",e.kind(),e.raw_os_error()))?;
        let p = root.join(crate::terminal_history::unique_filename_id(
            "provider-config-tmp",
        ));
        std::fs::write(
            &p,
            serde_json::to_vec_pretty(self).map_err(|_| "Provider设置编码失败")?,
        )
        .map_err(|e| format!("Provider设置写入失败 kind={:?} os={:?}",e.kind(),e.raw_os_error()))?;
        std::fs::rename(p, root.join("ai-provider.json")).map_err(|e| format!("Provider设置保存失败 kind={:?} os={:?}",e.kind(),e.raw_os_error()))
    }
    pub fn backend(&self, key: &str) -> Result<Arc<dyn AiProvider>, String> {
        self.validate()?;
        if key.trim().is_empty() || key.chars().any(char::is_control) {
            return Err("API key为空或非法；重启后需重填（仅内存，不导入真实keyring）".into());
        }
        let client = reqwest::Client::builder()
            .no_proxy()
            .redirect(reqwest::redirect::Policy::none())
            .connect_timeout(Duration::from_secs(3))
            .timeout(Duration::from_secs(self.timeout_seconds))
            .build()
            .map_err(|_| "HTTP client初始化失败")?;
        Ok(Arc::new(SafeProvider {
            inner: OpenAiProvider::with_client(
                "openai-compatible",
                key,
                &self.endpoint,
                Vec::<ModelInfo>::new(),
                Some(client),
            ),
            key: key.to_owned(),
        }))
    }
}
struct SafeProvider {
    inner: OpenAiProvider,
    key: String,
}
fn safe_error(e: anyhow::Error) -> anyhow::Error {
    let s = e.to_string();
    let message = if s.starts_with("OpenAI API error 401") {
        "HTTP401：认证失败（响应正文已隐藏）"
    } else if s.starts_with("OpenAI API error 403") {
        "HTTP403：无权限（响应正文已隐藏）"
    } else if s.contains("超时") || s.contains("timed out") {
        "Provider请求超时"
    } else if s.contains("断流") {
        "Provider断流/连接错误"
    } else {
        "Provider网络/协议请求失败（URL细节及响应正文已隐藏）"
    };
    anyhow::anyhow!(message)
}
fn redact_event(event: StreamEvent, key: &str) -> StreamEvent {
    match event {
        StreamEvent::ContentDelta { text } => StreamEvent::ContentDelta {
            text: text.replace(key, "[REDACTED]"),
        },
        StreamEvent::ReasoningDelta { text } => StreamEvent::ReasoningDelta {
            text: text.replace(key, "[REDACTED]"),
        },
        StreamEvent::ToolCall {
            id,
            name,
            arguments,
        } => StreamEvent::ToolCall {
            id: id.replace(key, "[REDACTED]"),
            name: name.replace(key, "[REDACTED]"),
            arguments: arguments.replace(key, "[REDACTED]"),
        },
        StreamEvent::Error { .. } => StreamEvent::Error {
            message: "Provider流式错误（正文已隐藏）".into(),
        },
        other => other,
    }
}
#[async_trait::async_trait]
impl AiProvider for SafeProvider {
    fn name(&self) -> &str {
        "openai-compatible"
    }
    fn models(&self) -> Vec<ModelInfo> {
        self.inner.models()
    }
    async fn chat(&self, _: ChatRequest) -> anyhow::Result<ChatResponse> {
        anyhow::bail!("本native入口仅接流式终端请求")
    }
    async fn chat_stream(
        &self,
        request: ChatRequest,
    ) -> anyhow::Result<Pin<Box<dyn Stream<Item = anyhow::Result<StreamEvent>> + Send>>> {
        let stream = self.inner.chat_stream(request).await.map_err(safe_error)?;
        let key = self.key.clone();
        Ok(Box::pin(futures_util::stream::unfold(
            (stream, false, false, key),
            |(mut stream, mut done, ended, key)| async move {
                if ended {
                    return None;
                }
                match stream.next().await {
                    Some(item) => {
                        let item = item.map_err(safe_error).map(|e| {
                            if matches!(e, StreamEvent::Done { .. }) {
                                done = true
                            };
                            redact_event(e, &key)
                        });
                        Some((item, (stream, done, false, key)))
                    }
                    None if !done => Some((
                        Err(anyhow::anyhow!(
                            "Provider断流：缺少完成事件，不执行不完整工具"
                        )),
                        (stream, done, true, key),
                    )),
                    None => None,
                }
            },
        )))
    }
}

#[cfg(test)]
mod error_tests {
    #[test]
    fn port_digits_cannot_become_http_status() {
        for port in [40123, 40323] {
            let e = super::safe_error(anyhow::anyhow!(
                "请求失败 (http://127.0.0.1:{port}/v1): 请求超时"
            ));
            assert!(e.to_string().contains("超时"));
            assert!(!e.to_string().contains("HTTP40"));
        }
    }
}
