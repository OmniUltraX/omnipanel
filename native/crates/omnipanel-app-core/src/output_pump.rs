//! 终端输出泵（会话 actor 的无头部分）。
//!
//! 把「从 PTY/SSH 链路按批读取输出」的策略从 GPUI 壳层下沉到 app-core：
//! - Tokio 后台任务事件驱动等待输出（`SshLink` 直接 `recv().await`，零轮询延迟），
//!   一轮内把已就绪的事件合并成批次；
//! - 非空批次送进无界 mpsc 并调用 `wake()`（由 UI 层传入 `UiBridge::mark`）；
//! - 链路关闭时发送带 `closed = true` 的收尾批次并退出任务；
//! - GPUI 主线程通过 [`OutputPump::try_drain`] 一次取走所有就绪批次，配合
//!   `UiBridge::begin_frame()` 做按帧合并。
//!
//! 本模块不依赖 GPUI：`wake` 只是一个 `Fn()` 回调，便于无头单测。

use std::sync::Arc;
use std::time::Duration;

use tokio::sync::mpsc;

use crate::ssh_link::{SshLink, SshLinkEvent};

/// 默认后台读取间隔（与 UI 刷新解耦：读得更勤，绘制按帧合并）。
pub const DEFAULT_PUMP_POLL_INTERVAL: Duration = Duration::from_millis(8);

/// 输出源抽象：`SshLink` 的生产实现，测试可注入假源。
///
/// `wait_event` 是事件驱动的等待原语：`SshLink` 直接 `recv().await`（零轮询延迟），
/// 测试假源用默认的空闲休眠实现。
pub trait OutputSource: Send + Sync + 'static {
    fn try_recv_all(&self) -> Vec<SshLinkEvent>;
    fn is_closed(&self) -> bool;
    fn wait_event(
        &self,
        idle: Duration,
    ) -> std::pin::Pin<Box<dyn std::future::Future<Output = Option<SshLinkEvent>> + Send + '_>>
    {
        Box::pin(async move {
            tokio::time::sleep(idle).await;
            None
        })
    }
}

impl OutputSource for SshLink {
    fn try_recv_all(&self) -> Vec<SshLinkEvent> {
        SshLink::try_recv_all(self)
    }

    fn is_closed(&self) -> bool {
        SshLink::is_closed(self)
    }

    fn wait_event(
        &self,
        idle: Duration,
    ) -> std::pin::Pin<Box<dyn std::future::Future<Output = Option<SshLinkEvent>> + Send + '_>>
    {
        Box::pin(async move { tokio::time::timeout(idle, self.recv()).await.ok().flatten() })
    }
}

/// 后台泵送给主线程的一批事件。`closed = true` 表示源已关闭（收尾信号）。
#[derive(Debug)]
pub struct PumpBatch {
    pub events: Vec<SshLinkEvent>,
    pub closed: bool,
}

/// 主线程一次 drain 的结果。
#[derive(Debug, Default)]
pub struct PumpDrain {
    pub events: Vec<SshLinkEvent>,
    /// 源已关闭或后台任务已结束。
    pub closed: bool,
}

/// 运行中的输出泵：持有接收端；后台任务由 Tokio runtime 驱动。
pub struct OutputPump {
    rx: mpsc::UnboundedReceiver<PumpBatch>,
}

impl OutputPump {
    /// 在当前 Tokio runtime 上下文内启动后台读取任务。
    pub fn spawn<S: OutputSource>(
        source: S,
        wake: impl Fn() + Send + Sync + 'static,
    ) -> Self {
        Self::spawn_on(&tokio::runtime::Handle::current(), source, wake)
    }

    /// 在指定 runtime handle 上启动后台读取任务（可从非 Tokio 线程调用）。
    pub fn spawn_on<S: OutputSource>(
        handle: &tokio::runtime::Handle,
        source: S,
        wake: impl Fn() + Send + Sync + 'static,
    ) -> Self {
        Self::spawn_on_with_interval(handle, source, wake, DEFAULT_PUMP_POLL_INTERVAL)
    }

    pub fn spawn_on_with_interval<S: OutputSource>(
        handle: &tokio::runtime::Handle,
        source: S,
        wake: impl Fn() + Send + Sync + 'static,
        interval: Duration,
    ) -> Self {
        let (tx, rx) = mpsc::unbounded_channel();
        handle.spawn(async move {
            let source = Arc::new(source);
            let wake = Arc::new(wake);
            loop {
                let mut events = source.try_recv_all();
                if events.is_empty() {
                    // 真实 SshLink 在这里直接 await 下一个事件（零轮询延迟）；
                    // 到 `interval` 仍无事件再检查关闭状态。
                    if let Some(event) = source.wait_event(interval).await {
                        events.push(event);
                        events.extend(source.try_recv_all());
                    }
                }
                if !events.is_empty() {
                    if tx.send(PumpBatch { events, closed: false }).is_err() {
                        break;
                    }
                    wake();
                }
                if source.is_closed() {
                    let _ = tx.send(PumpBatch {
                        events: Vec::new(),
                        closed: true,
                    });
                    wake();
                    break;
                }
            }
        });
        Self { rx }
    }

    /// 非阻塞取走所有就绪批次，合并为一次 drain 结果。
    pub fn try_drain(&mut self) -> PumpDrain {
        let mut out = PumpDrain::default();
        loop {
            match self.rx.try_recv() {
                Ok(batch) => {
                    out.events.extend(batch.events);
                    if batch.closed {
                        out.closed = true;
                    }
                }
                Err(mpsc::error::TryRecvError::Empty) => break,
                Err(mpsc::error::TryRecvError::Disconnected) => {
                    out.closed = true;
                    break;
                }
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
    use std::sync::Mutex;

    struct FakeSource {
        batches: Arc<Mutex<Vec<Vec<SshLinkEvent>>>>,
        closed: Arc<AtomicBool>,
    }

    impl OutputSource for FakeSource {
        fn try_recv_all(&self) -> Vec<SshLinkEvent> {
            let mut batches = self.batches.lock().unwrap();
            if batches.is_empty() {
                Vec::new()
            } else {
                batches.remove(0)
            }
        }

        fn is_closed(&self) -> bool {
            self.closed.load(Ordering::Relaxed)
        }
    }

    fn text(s: &str) -> SshLinkEvent {
        SshLinkEvent::Data(s.as_bytes().to_vec())
    }

    fn runtime() -> tokio::runtime::Runtime {
        tokio::runtime::Builder::new_multi_thread()
            .worker_threads(1)
            .enable_all()
            .build()
            .unwrap()
    }

    #[test]
    fn pump_batches_output_and_emits_closed_once() {
        let rt = runtime();
        let batches = Arc::new(Mutex::new(vec![vec![text("a")], vec![text("b"), text("c")]]));
        let closed = Arc::new(AtomicBool::new(false));
        let wakes = Arc::new(AtomicUsize::new(0));
        let wakes_for_cb = wakes.clone();
        let source = FakeSource {
            batches: batches.clone(),
            closed: closed.clone(),
        };
        let handle = rt.handle().clone();
        let mut pump = OutputPump::spawn_on_with_interval(
            &handle,
            source,
            move || {
                wakes_for_cb.fetch_add(1, Ordering::Relaxed);
            },
            Duration::from_millis(2),
        );
        let drain_until = |pump: &mut OutputPump, done: &dyn Fn(&PumpDrain) -> bool| {
            rt.block_on(async {
                for _ in 0..200 {
                    let d = pump.try_drain();
                    if done(&d) {
                        return d;
                    }
                    tokio::time::sleep(Duration::from_millis(2)).await;
                }
                panic!("pump did not deliver expected batches");
            })
        };
        let d = drain_until(&mut pump, &|d| d.events.len() == 3);
        assert_eq!(d.events.len(), 3, "two batches should merge in order");
        assert!(!d.closed);
        // 源关闭后应收到 closed 信号，且唤醒计数继续增长。
        closed.store(true, Ordering::Relaxed);
        let d = drain_until(&mut pump, &|d| d.closed);
        assert!(d.closed);
        let wakes_after_close = wakes.load(Ordering::Relaxed);
        assert!(wakes_after_close >= 2);
        // 任务退出后 receiver 断开，再次 drain 仍报告 closed。
        rt.block_on(async { tokio::time::sleep(Duration::from_millis(10)).await });
        assert!(pump.try_drain().closed);
    }
}