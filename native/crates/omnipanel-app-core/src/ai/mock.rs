use super::propose::propose_from_prompt;
use super::provider::{AiProvider, AiProviderKind};
use super::types::{AiError, AiEvent, ProviderStatus, StreamSession};
use crate::table::CancelToken;
use async_trait::async_trait;
use std::collections::HashSet;
use std::sync::{Arc, Mutex};
use std::time::Duration;

pub const MOCK_NOTICE: &str = "本地 mock 协议，不是真实模型";

/// Clearly labeled local mock used only for protocol / stream / approval tests.
#[derive(Debug, Clone)]
pub struct LabeledMockProvider {
    cancelled: Arc<Mutex<HashSet<String>>>,
    delay: Duration,
    chunk_delay: Duration,
    chunks: usize,
}

/// GUI-visible thinking delay before the first labeled text chunk.
pub const MOCK_GUI_THINK_MS: u64 = 400;
/// Delay between labeled mock text chunks so 流式输出 can be screenshotted.
pub const MOCK_GUI_CHUNK_MS: u64 = 350;
pub const MOCK_GUI_CHUNKS: usize = 4;

impl LabeledMockProvider {
    pub fn new() -> Self {
        Self {
            cancelled: Arc::new(Mutex::new(HashSet::new())),
            delay: Duration::from_millis(0),
            chunk_delay: Duration::from_millis(0),
            chunks: 1,
        }
    }

    pub fn slow() -> Self {
        Self::delayed(80)
    }

    /// GUI-visible stop window. Still a labeled mock, not a real model.
    /// Collecting `stream()` still returns one batch; use `observable_gui`
    /// + `stream_events` when the UI must show 流式输出 as a distinct state.
    pub fn delayed(ms: u64) -> Self {
        Self {
            cancelled: Arc::new(Mutex::new(HashSet::new())),
            delay: Duration::from_millis(ms),
            chunk_delay: Duration::from_millis(0),
            chunks: 1,
        }
    }

    /// Labeled mock used by the GUI only: thinking, then several text
    /// chunks with a visible delay, then the confirmation card. Does not
    /// change real-provider or HTTP-fixture semantics.
    pub fn observable_gui() -> Self {
        Self {
            cancelled: Arc::new(Mutex::new(HashSet::new())),
            delay: Duration::from_millis(MOCK_GUI_THINK_MS),
            chunk_delay: Duration::from_millis(MOCK_GUI_CHUNK_MS),
            chunks: MOCK_GUI_CHUNKS,
        }
    }

    fn is_cancelled(&self, id: &str) -> bool {
        self.cancelled
            .lock()
            .map(|g| g.contains(id))
            .unwrap_or(false)
    }
}

impl Default for LabeledMockProvider {
    fn default() -> Self {
        Self::new()
    }
}

#[async_trait]
impl AiProvider for LabeledMockProvider {
    fn kind(&self) -> AiProviderKind {
        AiProviderKind::LabeledMock
    }

    fn status(&self) -> ProviderStatus {
        ProviderStatus::LabeledMock { label: MOCK_NOTICE }
    }

    async fn start(&self, session: StreamSession) -> Result<Vec<AiEvent>, AiError> {
        self.stream(session, CancelToken::new()).await
    }

    async fn stream(
        &self,
        session: StreamSession,
        cancel: CancelToken,
    ) -> Result<Vec<AiEvent>, AiError> {
        let (tx, mut rx) = tokio::sync::mpsc::channel(16);
        self.stream_events(session, cancel, tx).await;
        let mut evs = Vec::new();
        while let Some(item) = rx.recv().await {
            evs.push(item?);
        }
        Ok(evs)
    }

    fn cancel(&self, session_id: &str) {
        if let Ok(mut g) = self.cancelled.lock() {
            g.insert(session_id.to_string());
        }
    }
}

impl LabeledMockProvider {
    /// Incremental labeled-mock events for the GUI. Always starts with the
    /// mock notice. Real providers are not used here.
    pub async fn stream_events(
        &self,
        session: StreamSession,
        cancel: CancelToken,
        tx: tokio::sync::mpsc::Sender<Result<AiEvent, AiError>>,
    ) {
        let send = |ev: AiEvent| {
            let tx = tx.clone();
            async move {
                let _ = tx.send(Ok(ev)).await;
            }
        };
        send(AiEvent::Notice {
            text: MOCK_NOTICE.into(),
        })
        .await;
        send(AiEvent::Thinking {
            text: "夹具思考步骤（不是真实模型）".into(),
        })
        .await;
        if self.delay > Duration::ZERO {
            tokio::time::sleep(self.delay).await;
        }
        if cancel.is_cancelled() || self.is_cancelled(&session.session_id) {
            send(AiEvent::Cancelled {
                session_id: session.session_id,
            })
            .await;
            return;
        }
        let pending =
            propose_from_prompt(&session.prompt, &session.session_id, &session.target_label);
        let full = format!(
            "准备在当前夹具会话提出一条命令（需你同意，不会自动执行）。{}",
            pending.execution_preview()
        );
        let parts = split_visible_chunks(&full, self.chunks.max(1));
        for (i, part) in parts.into_iter().enumerate() {
            if i > 0 && self.chunk_delay > Duration::ZERO {
                tokio::time::sleep(self.chunk_delay).await;
            } else if i == 0 && self.chunk_delay > Duration::ZERO {
                tokio::time::sleep(self.chunk_delay).await;
            }
            if cancel.is_cancelled() || self.is_cancelled(&session.session_id) {
                send(AiEvent::Cancelled {
                    session_id: session.session_id,
                })
                .await;
                return;
            }
            send(AiEvent::TextDelta { text: part }).await;
        }
        send(AiEvent::CommandProposed(pending)).await;
        send(AiEvent::Done {
            session_id: session.session_id,
        })
        .await;
    }
}

fn split_visible_chunks(text: &str, n: usize) -> Vec<String> {
    if n <= 1 || text.is_empty() {
        return vec![text.to_string()];
    }
    let chars: Vec<char> = text.chars().collect();
    let n = n.min(chars.len());
    let size = (chars.len() + n - 1) / n;
    chars
        .chunks(size)
        .map(|c| c.iter().collect::<String>())
        .filter(|s| !s.is_empty())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::StreamSession;
    use super::*;

    #[tokio::test]
    async fn observable_gui_emits_notice_then_stream_before_proposal() {
        let mock = LabeledMockProvider {
            cancelled: Arc::new(Mutex::new(HashSet::new())),
            delay: Duration::from_millis(5),
            chunk_delay: Duration::from_millis(5),
            chunks: 3,
        };
        let (tx, mut rx) = tokio::sync::mpsc::channel(16);
        let session = StreamSession::new("tab-stream", "只生令: echo MOCK-ROUND4")
            .with_target("fixture")
            .labeled_mock();
        tokio::spawn(async move {
            mock.stream_events(session, CancelToken::new(), tx).await;
        });
        let mut kinds = Vec::new();
        let mut saw_delta_before_proposal = false;
        let mut saw_proposal = false;
        let mut notice_first = None;
        while let Some(item) = rx.recv().await {
            let ev = item.expect("mock event");
            if notice_first.is_none() {
                notice_first = Some(matches!(&ev, AiEvent::Notice { text } if text == MOCK_NOTICE));
            }
            match ev {
                AiEvent::TextDelta { .. } if !saw_proposal => saw_delta_before_proposal = true,
                AiEvent::CommandProposed(_) => saw_proposal = true,
                _ => {}
            }
            kinds.push(
                format!("{ev:?}")
                    .split_once(' ')
                    .map(|p| p.0.to_string())
                    .unwrap_or_else(|| format!("{ev:?}")),
            );
        }
        assert_eq!(
            notice_first,
            Some(true),
            "must always label mock first: {kinds:?}"
        );
        assert!(
            saw_delta_before_proposal,
            "streaming chunks must precede the confirm card: {kinds:?}"
        );
        assert!(saw_proposal);
        let delta_count = kinds.iter().filter(|k| *k == "TextDelta").count();
        assert!(
            delta_count >= 2,
            "expected multiple text chunks, got {kinds:?}"
        );
    }
}
