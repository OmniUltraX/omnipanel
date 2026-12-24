//! `UiBridge`：Tokio 后台与会话层通往 GPUI 主线程的唯一薄层。
//!
//! 核心不变量（架构文档 §5）：**高频事件按帧合并，每帧最多一次通知**。
//!
//! 用法草图：
//! ```ignore
//! // 后台 / 会话 actor：更新共享状态后打脏标记（线程安全、无锁竞争）。
//! bridge.mark();
//! // UI 主线程：等待唤醒 → 开启一帧（等价 swap dirty=false）→ 重绘 / 更新 Entity。
//! bridge.notified().await;
//! if bridge.begin_frame() {
//!     entity.update(cx, |_, cx| cx.notify());
//! }
//! ```
//! `tokio::sync::Notify` 会为尚未被等待者消费的通知保留一个许可，因此
//! “先 mark 后 await”不会丢唤醒。

use std::future::Future;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Arc;

use tokio::runtime::Handle;
use tokio::sync::Notify;

/// 桥接统计（用于测试、调试面板与性能基线）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct BridgeStats {
    /// 后台调用 `mark` / `mark_dirty` 的总次数。
    pub marks: u64,
    /// 实际触发重绘帧的次数（`begin_frame` 返回 `true` 的次数）。
    pub frames: u64,
}

/// 帧级脏标记合并器，可在任意线程调用。
#[derive(Debug, Default)]
pub struct FrameCoalescer {
    dirty: AtomicBool,
    marks: AtomicU64,
    frames: AtomicU64,
}

impl FrameCoalescer {
    pub fn new() -> Self {
        Self::default()
    }

    /// 标记“有变化”。返回 `true` 表示本次调用把干净帧变为脏帧
    /// （即调用方应当唤醒 UI 一次）；同一帧内后续调用都返回 `false`。
    pub fn mark_dirty(&self) -> bool {
        self.marks.fetch_add(1, Ordering::Relaxed);
        !self.dirty.swap(true, Ordering::AcqRel)
    }

    pub fn is_dirty(&self) -> bool {
        self.dirty.load(Ordering::Acquire)
    }

    /// UI 主线程在消费更新前调用：清掉脏标记并记账。
    /// 返回 `true` 表示上一帧之后确实有变化。
    pub fn begin_frame(&self) -> bool {
        let was_dirty = self.dirty.swap(false, Ordering::AcqRel);
        if was_dirty {
            self.frames.fetch_add(1, Ordering::Relaxed);
        }
        was_dirty
    }

    pub fn stats(&self) -> BridgeStats {
        BridgeStats {
            marks: self.marks.load(Ordering::Relaxed),
            frames: self.frames.load(Ordering::Relaxed),
        }
    }
}

/// UI 桥：包装 [`FrameCoalescer`]、异步唤醒与可选的 Tokio 运行时句柄。
#[derive(Debug, Clone)]
pub struct UiBridge {
    coalescer: Arc<FrameCoalescer>,
    wake: Arc<Notify>,
    runtime: Option<Handle>,
}

impl UiBridge {
    pub fn new() -> Self {
        Self::new_with_runtime(None)
    }

    pub fn new_with_runtime(runtime: Option<Handle>) -> Self {
        Self {
            coalescer: Arc::new(FrameCoalescer::new()),
            wake: Arc::new(Notify::new()),
            runtime,
        }
    }

    /// 后台调用：标记脏并（仅首次）唤醒 UI。
    pub fn mark(&self) -> bool {
        let first = self.coalescer.mark_dirty();
        if first {
            self.wake.notify_one();
        }
        first
    }

    /// UI 调用：结束当前帧并返回是否真的有更新要消费。
    pub fn begin_frame(&self) -> bool {
        self.coalescer.begin_frame()
    }

    pub fn is_dirty(&self) -> bool {
        self.coalescer.is_dirty()
    }

    pub fn stats(&self) -> BridgeStats {
        self.coalescer.stats()
    }

    /// UI 调用：等待下一次唤醒（不会丢先到的通知）。
    pub async fn notified(&self) {
        self.wake.notified().await;
    }

    pub fn runtime(&self) -> Option<&Handle> {
        self.runtime.as_ref()
    }

    /// 在绑定的 Tokio 运行时上派发后台任务；未绑定运行时返回 `false`。
    pub fn spawn<F>(&self, future: F) -> bool
    where
        F: Future<Output = ()> + Send + 'static,
    {
        match &self.runtime {
            Some(handle) => {
                handle.spawn(future);
                true
            }
            None => false,
        }
    }
}

impl Default for UiBridge {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn marks_from_many_threads_coalesce_into_one_frame() {
        let bridge = UiBridge::new();
        std::thread::scope(|scope| {
            for _ in 0..8 {
                let bridge = bridge.clone();
                scope.spawn(move || {
                    for _ in 0..250 {
                        bridge.mark();
                    }
                });
            }
        });
        let stats = bridge.stats();
        assert_eq!(stats.marks, 2000);
        assert_eq!(stats.frames, 0);
        assert!(bridge.is_dirty());
        assert!(bridge.begin_frame(), "first frame consumes the dirty bit");
        assert!(!bridge.begin_frame(), "second frame has nothing to do");
        assert_eq!(
            bridge.stats(),
            BridgeStats {
                marks: 2000,
                frames: 1
            }
        );
        // 新的一轮变化开启新的一帧。
        assert!(bridge.mark());
        assert!(!bridge.mark());
        assert!(bridge.begin_frame());
        assert_eq!(bridge.stats().frames, 2);
    }

    #[tokio::test]
    async fn wake_is_not_lost_when_marked_before_waiting() {
        let bridge = UiBridge::new();
        assert!(bridge.mark());
        assert!(!bridge.mark());
        tokio::time::timeout(Duration::from_millis(200), bridge.notified())
            .await
            .expect("pending notification must resolve immediately");
        assert!(bridge.begin_frame());
    }

    #[tokio::test]
    async fn spawn_runs_only_when_runtime_is_bound() {
        let local_only = UiBridge::new();
        assert!(!local_only.spawn(async {}));

        let bridge = UiBridge::new_with_runtime(Some(tokio::runtime::Handle::current()));
        let (tx, rx) = tokio::sync::oneshot::channel();
        assert!(bridge.spawn(async move {
            bridge_mark_helper().await;
            let _ = tx.send("done");
        }));
        assert_eq!(rx.await.unwrap(), "done");
    }

    async fn bridge_mark_helper() {}
}