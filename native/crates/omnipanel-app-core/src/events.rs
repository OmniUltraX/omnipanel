//! 强类型应用事件与按主题过滤的事件总线。
//!
//! 约定（见 `native/docs/NEXTGEN-ARCHITECTURE.md` §5）：
//! - 领域/会话层只发布结构化 [`AppEventKind`]，不直接触碰任何 UI 类型；
//! - UI 层通过 [`EventBus::subscribe`] 拿到 [`EventSubscription`]，可按
//!   [`EventTopic`] 过滤，再经 `omnipanel-ui::UiBridge` 合并到帧；
//! - 每个事件带单调递增 `seq`，便于调试与丢帧诊断（`Lagged` 时可直接上报）。

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

use tokio::sync::broadcast;

/// 事件主题：用于订阅端过滤与未来按模块分发。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum EventTopic {
    Workspace,
    Terminal,
    Ai,
    Database,
    Task,
    Settings,
    Module,
}

/// 结构化事件载荷。所有字段都是 `Send + 'static` 的普通数据。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AppEventKind {
    /// 标签页打开/关闭/切换/标题变化等布局变化。
    WorkspaceChanged,
    /// 某终端标签收到 PTY 数据（`bytes` 为本批字节数，不携带正文）。
    TerminalData { tab_id: String, bytes: usize },
    /// 终端会话退出。
    TerminalExit { tab_id: String, code: Option<i32> },
    /// AI 流式文本增量。
    AiDelta {
        tab_id: String,
        request_id: u64,
        text: String,
    },
    /// AI 阶段变化（Streaming / AwaitingApproval / Done / Failed…）。
    AiStatus { tab_id: String, status: String },
    /// 后台任务开始。
    TaskStarted { task_id: u64, kind: String },
    /// 后台任务结束。
    TaskFinished { task_id: u64, outcome: String },
    /// 设置项变化（用于热更新订阅者）。
    SettingsChanged { key: String },
    /// 面向用户的一次性提示。
    Notice { message: String },
}

impl AppEventKind {
    pub fn topic(&self) -> EventTopic {
        match self {
            Self::WorkspaceChanged => EventTopic::Workspace,
            Self::TerminalData { .. } | Self::TerminalExit { .. } => EventTopic::Terminal,
            Self::AiDelta { .. } | Self::AiStatus { .. } | Self::Notice { .. } => EventTopic::Ai,
            Self::TaskStarted { .. } | Self::TaskFinished { .. } => EventTopic::Task,
            Self::SettingsChanged { .. } => EventTopic::Settings,
        }
    }
}

/// 带全局序号的事件信封。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AppEvent {
    pub seq: u64,
    pub topic: EventTopic,
    pub kind: AppEventKind,
}

/// 多生产者多消费者事件总线（基于 `tokio::sync::broadcast`）。
///
/// 慢订阅者被覆盖时收到 `Lagged(n)`，不会阻塞发布方；这与“UI 按帧合并、
/// 高频流可丢弃中间态”的设计一致。
#[derive(Debug, Clone)]
pub struct EventBus {
    sender: broadcast::Sender<AppEvent>,
    seq: Arc<AtomicU64>,
    capacity: usize,
}

impl EventBus {
    pub fn new(capacity: usize) -> Self {
        let capacity = capacity.max(1);
        let (sender, _) = broadcast::channel(capacity);
        Self {
            sender,
            seq: Arc::new(AtomicU64::new(0)),
            capacity,
        }
    }

    pub fn capacity(&self) -> usize {
        self.capacity
    }

    pub fn subscriber_count(&self) -> usize {
        self.sender.receiver_count()
    }

    /// 发布事件并返回其信封。没有订阅者时也会推进序号并返回事件。
    pub fn publish(&self, kind: AppEventKind) -> AppEvent {
        let seq = self.seq.fetch_add(1, Ordering::Relaxed) + 1;
        let topic = kind.topic();
        let event = AppEvent { seq, topic, kind };
        let _ = self.sender.send(event.clone());
        event
    }

    pub fn subscribe(&self) -> EventSubscription {
        EventSubscription {
            receiver: self.sender.subscribe(),
            topic: None,
        }
    }

    /// 当前已发布的最新序号（用于测试/诊断）。
    pub fn last_seq(&self) -> u64 {
        self.seq.load(Ordering::Relaxed)
    }
}

impl Default for EventBus {
    fn default() -> Self {
        Self::new(1024)
    }
}

/// 事件订阅句柄，可按主题过滤。取消订阅即 drop。
#[derive(Debug)]
pub struct EventSubscription {
    receiver: broadcast::Receiver<AppEvent>,
    topic: Option<EventTopic>,
}

impl EventSubscription {
    /// 只接收指定主题的事件，其余事件在内部丢弃。
    pub fn on_topic(mut self, topic: EventTopic) -> Self {
        self.topic = Some(topic);
        self
    }

    fn accepts(&self, event: &AppEvent) -> bool {
        self.topic.is_none_or(|topic| topic == event.topic)
    }

    /// 异步等待下一条匹配事件。
    pub async fn recv(&mut self) -> Result<AppEvent, RecvError> {
        loop {
            match self.receiver.recv().await {
                Ok(event) if self.accepts(&event) => return Ok(event),
                Ok(_) => continue,
                Err(broadcast::error::RecvError::Lagged(skipped)) => {
                    return Err(RecvError::Lagged(skipped));
                }
                Err(broadcast::error::RecvError::Closed) => return Err(RecvError::Closed),
            }
        }
    }

    /// 非阻塞尝试取一条匹配事件。
    pub fn try_recv(&mut self) -> Result<AppEvent, TryRecvError> {
        loop {
            match self.receiver.try_recv() {
                Ok(event) if self.accepts(&event) => return Ok(event),
                Ok(_) => continue,
                Err(broadcast::error::TryRecvError::Lagged(skipped)) => {
                    return Err(TryRecvError::Lagged(skipped));
                }
                Err(broadcast::error::TryRecvError::Empty) => return Err(TryRecvError::Empty),
                Err(broadcast::error::TryRecvError::Closed) => return Err(TryRecvError::Closed),
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RecvError {
    Lagged(u64),
    Closed,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TryRecvError {
    Lagged(u64),
    Empty,
    Closed,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn publish_assigns_monotonic_sequence_and_topic() {
        let bus = EventBus::new(8);
        let a = bus.publish(AppEventKind::WorkspaceChanged);
        let b = bus.publish(AppEventKind::TerminalData {
            tab_id: "tab-1".into(),
            bytes: 42,
        });
        let c = bus.publish(AppEventKind::Notice {
            message: "hi".into(),
        });
        assert_eq!((a.seq, b.seq, c.seq), (1, 2, 3));
        assert_eq!(a.topic, EventTopic::Workspace);
        assert_eq!(b.topic, EventTopic::Terminal);
        assert_eq!(c.topic, EventTopic::Ai);
        assert_eq!(bus.last_seq(), 3);
    }

    #[tokio::test]
    async fn subscription_filters_by_topic() {
        let bus = EventBus::new(16);
        let mut terminal = bus.subscribe().on_topic(EventTopic::Terminal);
        let mut all = bus.subscribe();
        bus.publish(AppEventKind::WorkspaceChanged);
        bus.publish(AppEventKind::TerminalData {
            tab_id: "tab-1".into(),
            bytes: 10,
        });
        bus.publish(AppEventKind::AiDelta {
            tab_id: "tab-1".into(),
            request_id: 7,
            text: "你好".into(),
        });
        let first = terminal.recv().await.expect("terminal event");
        assert_eq!(
            first.kind,
            AppEventKind::TerminalData {
                tab_id: "tab-1".into(),
                bytes: 10
            }
        );
        // 全量订阅者按发布顺序看到 3 条。
        let seen = [
            all.recv().await.unwrap().seq,
            all.recv().await.unwrap().seq,
            all.recv().await.unwrap().seq,
        ];
        assert_eq!(seen, [1, 2, 3]);
    }

    #[tokio::test]
    async fn slow_subscriber_lags_without_blocking_publisher() {
        let bus = EventBus::new(2);
        let mut slow = bus.subscribe();
        for i in 0..5 {
            bus.publish(AppEventKind::TaskStarted {
                task_id: i,
                kind: "query".into(),
            });
        }
        match slow.recv().await {
            Err(RecvError::Lagged(skipped)) => assert!(skipped >= 3, "skipped={skipped}"),
            other => panic!("expected lag, got {other:?}"),
        }
    }
}