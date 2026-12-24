//! 全局命令/动作注册表（命令面板的数据源，无 UI 依赖）。
//!
//! 对应现役前端各模块向命令面板注册条目的能力；后续命令面板组件直接读
//! [`CommandRegistry::search`] 的结果即可，不反向依赖任何模块。

/// 一条可在命令面板中触发的命令元数据。
///
/// `id` 同时是动作路由键（`"terminal.open_local"`），执行器由 `app-core`
/// 或模块注册时绑定；本表只负责检索与展示所需的信息。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommandEntry {
    pub id: String,
    pub title: String,
    pub category: String,
    pub keywords: Vec<String>,
    pub shortcut: Option<String>,
}

impl CommandEntry {
    pub fn new(
        id: impl Into<String>,
        title: impl Into<String>,
        category: impl Into<String>,
    ) -> Self {
        Self {
            id: id.into(),
            title: title.into(),
            category: category.into(),
            keywords: Vec::new(),
            shortcut: None,
        }
    }

    pub fn keyword(mut self, keyword: impl Into<String>) -> Self {
        self.keywords.push(keyword.into());
        self
    }

    pub fn shortcut(mut self, shortcut: impl Into<String>) -> Self {
        self.shortcut = Some(shortcut.into());
        self
    }
}

/// 一次检索命中。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommandMatch<'a> {
    pub entry: &'a CommandEntry,
    pub score: i32,
}

#[derive(Debug, Default, Clone)]
pub struct CommandRegistry {
    entries: Vec<CommandEntry>,
}

impl CommandRegistry {
    pub fn new() -> Self {
        Self::default()
    }

    /// 注册命令；重复 `id` 返回 `false` 且不覆盖已有条目。
    pub fn register(&mut self, entry: CommandEntry) -> bool {
        if self.entries.iter().any(|e| e.id == entry.id) {
            return false;
        }
        self.entries.push(entry);
        true
    }

    pub fn remove(&mut self, id: &str) -> bool {
        let before = self.entries.len();
        self.entries.retain(|e| e.id != id);
        self.entries.len() != before
    }

    pub fn entries(&self) -> &[CommandEntry] {
        &self.entries
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub fn get(&self, id: &str) -> Option<&CommandEntry> {
        self.entries.iter().find(|e| e.id == id)
    }

    /// 大小写不敏感的检索：标题子串 > 关键词子串 > 标题模糊子序列。
    /// 空查询按注册顺序返回前 `limit` 条。
    pub fn search(&self, query: &str, limit: usize) -> Vec<CommandMatch<'_>> {
        let query = query.trim().to_lowercase();
        if limit == 0 {
            return Vec::new();
        }
        if query.is_empty() {
            return self
                .entries
                .iter()
                .take(limit)
                .map(|entry| CommandMatch { entry, score: 0 })
                .collect();
        }
        let mut hits: Vec<CommandMatch<'_>> = self
            .entries
            .iter()
            .filter_map(|entry| score_entry(entry, &query).map(|score| CommandMatch { entry, score }))
            .collect();
        hits.sort_by(|a, b| {
            b.score
                .cmp(&a.score)
                .then_with(|| a.entry.id.cmp(&b.entry.id))
        });
        hits.truncate(limit);
        hits
    }
}

fn score_entry(entry: &CommandEntry, query: &str) -> Option<i32> {
    let title = entry.title.to_lowercase();
    let mut best: Option<i32> = None;
    let mut consider = |score: i32| {
        best = Some(best.map_or(score, |current: i32| current.max(score)));
    };
    if let Some(pos) = title.find(query) {
        let mut score = 100 - pos.min(40) as i32;
        if pos == 0 {
            score += 20;
        }
        consider(score);
    }
    if entry.id.to_lowercase().contains(query) {
        consider(70);
    }
    if entry.category.to_lowercase().contains(query) {
        consider(50);
    }
    for keyword in &entry.keywords {
        if keyword.to_lowercase().contains(query) {
            consider(60);
        }
    }
    if let Some(span) = fuzzy_subsequence_span(&title, query) {
        consider(30 - span.min(20) as i32);
    }
    best
}

/// 查询字符按序出现在文本中时返回覆盖跨度（越小匹配越紧凑）。
fn fuzzy_subsequence_span(haystack: &str, needle: &str) -> Option<usize> {
    let hay: Vec<char> = haystack.chars().collect();
    let mut needle = needle.chars().peekable();
    let mut first = None;
    let mut last = 0;
    for (i, ch) in hay.iter().enumerate() {
        match needle.peek() {
            Some(&want) if want == *ch => {
                first.get_or_insert(i);
                last = i;
                needle.next();
            }
            Some(_) => {}
            None => break,
        }
    }
    if needle.peek().is_none() {
        first.map(|f| last - f)
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> CommandRegistry {
        let mut registry = CommandRegistry::new();
        assert!(registry.register(
            CommandEntry::new("terminal.open_local", "新建本地终端", "终端")
                .keyword("local")
                .keyword("pty")
                .shortcut("Ctrl+Shift+T")
        ));
        assert!(registry.register(
            CommandEntry::new("terminal.open_ssh", "新建 SSH 连接", "终端").keyword("ssh")
        ));
        assert!(registry.register(CommandEntry::new(
            "database.refresh",
            "刷新数据库表",
            "数据库"
        )));
        registry
    }

    #[test]
    fn duplicate_ids_are_rejected_and_removal_works() {
        let mut registry = sample();
        assert!(!registry.register(CommandEntry::new("terminal.open_local", "重复", "终端")));
        assert_eq!(registry.len(), 3);
        assert!(registry.remove("database.refresh"));
        assert!(!registry.remove("database.refresh"));
        assert_eq!(registry.len(), 2);
    }

    #[test]
    fn search_ranks_title_prefix_then_keywords_then_fuzzy() {
        let registry = sample();
        let hits = registry.search("终端", 10);
        assert_eq!(hits[0].entry.id, "terminal.open_local");
        assert!(hits.iter().any(|h| h.entry.id == "terminal.open_ssh"));
        let hits = registry.search("pty", 10);
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].entry.id, "terminal.open_local");
        let hits = registry.search("数据库", 10);
        assert_eq!(hits[0].entry.id, "database.refresh");
        // 子序列：刷……表
        let hits = registry.search("刷表", 10);
        assert_eq!(hits[0].entry.id, "database.refresh");
        assert_eq!(registry.search("zzzz-not-found", 10).len(), 0);
        assert_eq!(registry.search("", 2).len(), 2);
        assert_eq!(registry.search("", 0).len(), 0);
    }
}