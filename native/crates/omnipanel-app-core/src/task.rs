//! Shared async task identity, cancel tokens, and tab lifecycle.
//!
//! Used by terminal AI streams and database queries so a late result cannot
//! land on a closed tab or a superseded request. Switching tabs does not
//! move events onto the newly active tab; the source tab keeps isolated
//! updates until it is closed.

use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use std::time::Instant;

pub use crate::table::CancelToken;

static NEXT_REQUEST_ID: AtomicU64 = AtomicU64::new(1);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct RequestId(pub u64);

impl RequestId {
    pub fn next() -> Self {
        Self(NEXT_REQUEST_ID.fetch_add(1, Ordering::Relaxed))
    }
}

impl std::fmt::Display for RequestId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "req-{}", self.0)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TaskKind {
    AiStream,
    DbQuery,
}

#[derive(Debug, Clone)]
pub struct LiveTask {
    pub id: RequestId,
    pub tab_id: String,
    pub kind: TaskKind,
    pub cancel: CancelToken,
    pub started: Instant,
}

#[derive(Debug, Default)]
pub struct TaskRegistry {
    current: HashMap<String, LiveTask>,
}

impl TaskRegistry {
    pub fn new() -> Self {
        Self::default()
    }

    /// Start a request for `tab_id`. A previous in-flight request on the same
    /// tab is cancelled so its late events will not be accepted.
    pub fn begin(&mut self, tab_id: impl Into<String>, kind: TaskKind) -> LiveTask {
        let tab_id = tab_id.into();
        self.cancel_tab(&tab_id);
        let task = LiveTask {
            id: RequestId::next(),
            tab_id: tab_id.clone(),
            kind,
            cancel: CancelToken::new(),
            started: Instant::now(),
        };
        self.current.insert(tab_id, task.clone());
        task
    }

    pub fn get(&self, tab_id: &str) -> Option<&LiveTask> {
        self.current.get(tab_id)
    }

    pub fn is_current(&self, tab_id: &str, id: RequestId) -> bool {
        self.current
            .get(tab_id)
            .map(|t| t.id == id)
            .unwrap_or(false)
    }

    /// Cancel a specific request if it is still the tab's current one.
    pub fn cancel(&mut self, tab_id: &str, id: RequestId) -> bool {
        if let Some(task) = self.current.get(tab_id) {
            if task.id == id {
                task.cancel.cancel();
                return true;
            }
        }
        false
    }

    pub fn cancel_tab(&mut self, tab_id: &str) {
        if let Some(task) = self.current.get(tab_id) {
            task.cancel.cancel();
        }
    }

    /// Close the tab: cancel work and drop the slot so late events are rejected.
    pub fn close_tab(&mut self, tab_id: &str) {
        if let Some(task) = self.current.remove(tab_id) {
            task.cancel.cancel();
        }
    }

    /// Mark a successful or failed completion. A superseded id is ignored.
    pub fn complete(&mut self, tab_id: &str, id: RequestId) {
        if self.is_current(tab_id, id) {
            self.current.remove(tab_id);
        }
    }
}

/// Shared handle used when a UI or test wants to accept or drop a result.
#[derive(Debug, Clone)]
pub struct DeliveryGate {
    inner: Arc<std::sync::Mutex<TaskRegistry>>,
}

impl DeliveryGate {
    pub fn new() -> Self {
        Self {
            inner: Arc::new(std::sync::Mutex::new(TaskRegistry::new())),
        }
    }

    pub fn begin(&self, tab_id: impl Into<String>, kind: TaskKind) -> LiveTask {
        self.inner
            .lock()
            .expect("task registry")
            .begin(tab_id, kind)
    }

    pub fn is_current(&self, tab_id: &str, id: RequestId) -> bool {
        self.inner
            .lock()
            .map(|g| g.is_current(tab_id, id))
            .unwrap_or(false)
    }

    pub fn cancel(&self, tab_id: &str, id: RequestId) -> bool {
        self.inner
            .lock()
            .map(|mut g| g.cancel(tab_id, id))
            .unwrap_or(false)
    }

    pub fn close_tab(&self, tab_id: &str) {
        if let Ok(mut g) = self.inner.lock() {
            g.close_tab(tab_id);
        }
    }

    pub fn complete(&self, tab_id: &str, id: RequestId) {
        if let Ok(mut g) = self.inner.lock() {
            g.complete(tab_id, id);
        }
    }

    pub fn current_id(&self, tab_id: &str) -> Option<RequestId> {
        self.inner
            .lock()
            .ok()
            .and_then(|g| g.get(tab_id).map(|t| t.id))
    }
}

impl Default for DeliveryGate {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn late_events_drop_after_close_or_supersede() {
        let mut reg = TaskRegistry::new();
        let first = reg.begin("tab-a", TaskKind::DbQuery);
        assert!(reg.is_current("tab-a", first.id));
        let second = reg.begin("tab-a", TaskKind::DbQuery);
        assert!(first.cancel.is_cancelled());
        assert!(!reg.is_current("tab-a", first.id));
        assert!(reg.is_current("tab-a", second.id));
        // Isolation: another tab is independent.
        let other = reg.begin("tab-b", TaskKind::AiStream);
        assert!(reg.is_current("tab-a", second.id));
        assert!(reg.is_current("tab-b", other.id));
        reg.close_tab("tab-a");
        assert!(second.cancel.is_cancelled());
        assert!(!reg.is_current("tab-a", second.id));
        assert!(reg.is_current("tab-b", other.id));
    }
}
