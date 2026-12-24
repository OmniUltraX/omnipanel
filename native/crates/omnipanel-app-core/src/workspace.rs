//! Shared workspace model: TabId, live tabs, per-tab query context, input mode.

use std::fmt;

use crate::ai::TerminalInputMode;

/// Stable tab identity. Never reused after close in a single process.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct TabId(pub u64);

impl fmt::Display for TabId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "tab-{}", self.0)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ModuleKind {
    Terminal,
    Database,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TabKind {
    Terminal {
        connection_id: String,
        input_mode: TerminalInputMode,
        title: String,
    },
    Table {
        name: String,
        connection_id: String,
    },
    Query {
        connection_id: String,
        sql: String,
        label: String,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WorkspaceTab {
    pub id: TabId,
    pub kind: TabKind,
}

impl WorkspaceTab {
    pub fn title(&self) -> String {
        match &self.kind {
            TabKind::Terminal { title, .. } => title.clone(),
            TabKind::Table { name, .. } => name.clone(),
            TabKind::Query { label, .. } => {
                if label.trim().is_empty() {
                    "查询结果".into()
                } else {
                    label.clone()
                }
            }
        }
    }

    pub fn module(&self) -> ModuleKind {
        match self.kind {
            TabKind::Terminal { .. } => ModuleKind::Terminal,
            TabKind::Table { .. } | TabKind::Query { .. } => ModuleKind::Database,
        }
    }

    pub fn connection_id(&self) -> &str {
        match &self.kind {
            TabKind::Terminal { connection_id, .. }
            | TabKind::Table { connection_id, .. }
            | TabKind::Query { connection_id, .. } => connection_id,
        }
    }
}

#[derive(Debug, Clone)]
pub struct Workspace {
    next_id: u64,
    tabs: Vec<WorkspaceTab>,
    active: Option<TabId>,
}

impl Workspace {
    pub fn new() -> Self {
        Self {
            next_id: 1,
            tabs: Vec::new(),
            active: None,
        }
    }

    pub fn with_startup_terminal(connection_id: impl Into<String>) -> Self {
        let mut ws = Self::new();
        let id = ws.open_terminal(connection_id, "本地终端");
        ws.select(id);
        ws
    }

    fn alloc(&mut self) -> TabId {
        let id = TabId(self.next_id);
        self.next_id += 1;
        id
    }

    pub fn tabs(&self) -> &[WorkspaceTab] {
        &self.tabs
    }

    pub fn active_id(&self) -> Option<TabId> {
        self.active
    }

    pub fn active(&self) -> Option<&WorkspaceTab> {
        let id = self.active?;
        self.tabs.iter().find(|t| t.id == id)
    }

    pub fn active_mut(&mut self) -> Option<&mut WorkspaceTab> {
        let id = self.active?;
        self.tabs.iter_mut().find(|t| t.id == id)
    }

    pub fn get(&self, id: TabId) -> Option<&WorkspaceTab> {
        self.tabs.iter().find(|t| t.id == id)
    }

    pub fn get_mut(&mut self, id: TabId) -> Option<&mut WorkspaceTab> {
        self.tabs.iter_mut().find(|t| t.id == id)
    }

    pub fn visible_in(&self, module: ModuleKind) -> Vec<&WorkspaceTab> {
        self.tabs.iter().filter(|t| t.module() == module).collect()
    }

    pub fn set_terminal_title(&mut self, id: TabId, title: impl Into<String>) {
        if let Some(tab) = self.get_mut(id) {
            if let TabKind::Terminal { title: t, .. } = &mut tab.kind {
                *t = title.into();
            }
        }
    }

    pub fn open_terminal(
        &mut self,
        connection_id: impl Into<String>,
        title: impl Into<String>,
    ) -> TabId {
        let id = self.alloc();
        self.tabs.push(WorkspaceTab {
            id,
            kind: TabKind::Terminal {
                connection_id: connection_id.into(),
                input_mode: TerminalInputMode::default(),
                title: title.into(),
            },
        });
        self.active = Some(id);
        id
    }

    pub fn open_or_focus_table(&mut self, connection_id: &str, name: &str) -> TabId {
        if let Some(existing) = self.tabs.iter().find(|t| {
            matches!(
                &t.kind,
                TabKind::Table { name: n, connection_id: c }
                    if n == name && c == connection_id
            )
        }) {
            self.active = Some(existing.id);
            return existing.id;
        }
        let id = self.alloc();
        self.tabs.push(WorkspaceTab {
            id,
            kind: TabKind::Table {
                name: name.to_string(),
                connection_id: connection_id.to_string(),
            },
        });
        self.active = Some(id);
        id
    }

    pub fn open_query(
        &mut self,
        connection_id: &str,
        sql: &str,
        label: &str,
        reuse_active_query: bool,
    ) -> TabId {
        if reuse_active_query {
            if let Some(tab) = self.active_mut() {
                if let TabKind::Query {
                    connection_id: c,
                    sql: s,
                    label: l,
                } = &mut tab.kind
                {
                    *c = connection_id.to_string();
                    *s = sql.to_string();
                    *l = label.to_string();
                    return tab.id;
                }
            }
        }
        let id = self.alloc();
        self.tabs.push(WorkspaceTab {
            id,
            kind: TabKind::Query {
                connection_id: connection_id.to_string(),
                sql: sql.to_string(),
                label: label.to_string(),
            },
        });
        self.active = Some(id);
        id
    }

    pub fn select(&mut self, id: TabId) -> bool {
        if self.tabs.iter().any(|t| t.id == id) {
            self.active = Some(id);
            true
        } else {
            false
        }
    }

    /// Close a tab. Returns the closed tab so the caller can drop its session.
    pub fn close(&mut self, id: TabId) -> Option<WorkspaceTab> {
        let ix = self.tabs.iter().position(|t| t.id == id)?;
        let removed = self.tabs.remove(ix);
        if self.active == Some(id) {
            self.active = if ix > 0 {
                self.tabs.get(ix - 1).map(|t| t.id)
            } else {
                self.tabs.first().map(|t| t.id)
            };
        }
        Some(removed)
    }

    pub fn set_input_mode(&mut self, id: TabId, mode: TerminalInputMode) -> bool {
        match self.get_mut(id).map(|t| &mut t.kind) {
            Some(TabKind::Terminal { input_mode, .. }) => {
                *input_mode = mode;
                true
            }
            _ => false,
        }
    }

    pub fn input_mode(&self, id: TabId) -> Option<TerminalInputMode> {
        match self.get(id).map(|t| &t.kind) {
            Some(TabKind::Terminal { input_mode, .. }) => Some(*input_mode),
            _ => None,
        }
    }
}

impl Default for Workspace {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::connections::FIXTURE_SSH_ID;

    #[test]
    fn independent_tabs_and_close_cleanup_identity() {
        let mut ws = Workspace::with_startup_terminal(FIXTURE_SSH_ID);
        let t1 = ws.active_id().unwrap();
        let t2 = ws.open_terminal(FIXTURE_SSH_ID, "本地终端 2");
        assert_ne!(t1, t2);
        assert_eq!(ws.tabs().len(), 2);
        assert_eq!(ws.active_id(), Some(t2));
        ws.set_input_mode(t2, TerminalInputMode::External);
        assert_eq!(ws.input_mode(t1), Some(TerminalInputMode::Interactive));
        assert_eq!(ws.input_mode(t2), Some(TerminalInputMode::External));
        let closed = ws.close(t2).unwrap();
        assert_eq!(closed.id, t2);
        assert_eq!(ws.active_id(), Some(t1));
        assert!(ws.get(t2).is_none());
        // IDs are not reused
        let t3 = ws.open_terminal(FIXTURE_SSH_ID, "本地终端 3");
        assert_ne!(t3, t2);
    }

    #[test]
    fn table_and_query_contexts_are_per_tab() {
        let mut ws = Workspace::new();
        let a = ws.open_or_focus_table("db", "orders");
        let q1 = ws.open_query("db", "select 1", "查询 1", false);
        let q2 = ws.open_query("db", "select 2", "查询 2", false);
        assert_ne!(q1, q2);
        assert_eq!(ws.get(q1).unwrap().title(), "查询 1");
        match &ws.get(q2).unwrap().kind {
            TabKind::Query { sql, .. } => assert_eq!(sql, "select 2"),
            _ => panic!("expected query"),
        }
        let again = ws.open_or_focus_table("db", "orders");
        assert_eq!(again, a);
        assert_eq!(ws.visible_in(ModuleKind::Database).len(), 3);
    }
}
