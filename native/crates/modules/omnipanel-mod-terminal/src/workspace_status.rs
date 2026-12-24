//! Pure helpers for workspace status text so the bar follows the live tab
//! (not the last sidebar highlight). No GPUI types, easy to unit-test.

/// Best-effort label for a validated read-only SELECT: the first simple
/// identifier after `FROM`, otherwise the generic "查询结果".
pub fn query_source_label(sql: &str) -> String {
    let lower = sql.to_ascii_lowercase();
    let Some(idx) = lower.find(" from ") else {
        return "查询结果".into();
    };
    let rest = sql[idx + 6..].trim();
    let token = rest
        .split(|c: char| c.is_whitespace() || matches!(c, ',' | ';' | ')' | '('))
        .find(|s| !s.is_empty())
        .unwrap_or("");
    let ident = token
        .trim_matches('\'')
        .trim_matches('"')
        .trim_matches('`')
        .trim_matches('[')
        .trim_matches(']');
    if ident.is_empty()
        || !ident.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
        || ident.eq_ignore_ascii_case("select")
    {
        return "查询结果".into();
    }
    ident.to_string()
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LiveWorkspace {
    Terminal {
        ssh_label: String,
        alt_screen: bool,
        cols: u16,
        rows: u16,
        scroll_back: usize,
        /// Official-aligned PTY gate: empty when idle, otherwise 命令运行中 / 提示符未知.
        pty_gate: String,
    },
    TableBrowse {
        table: String,
        page: String,
    },
    ReadonlyQuery {
        label: String,
        page: String,
    },
}

pub fn status_left(live: &LiveWorkspace) -> String {
    match live {
        LiveWorkspace::Terminal {
            ssh_label,
            alt_screen,
            cols,
            rows,
            scroll_back,
            pty_gate,
        } => {
            let alt = if *alt_screen { " · 备用屏" } else { "" };
            let scroll = if *scroll_back > 0 {
                format!(" · 历史上滚 {scroll_back} 行")
            } else {
                String::new()
            };
            format!(
                "已连接 · Local PTY Ready · 本机终端 · {ssh_label}{alt}{pty_gate}{scroll} · {cols}×{rows}"
            )
        }
        LiveWorkspace::TableBrowse { table, page } => {
            format!("数据库 · 表浏览 · {table} · {page}")
        }
        LiveWorkspace::ReadonlyQuery { label, page } => {
            format!("数据库 · 只读查询 · {label} · {page}")
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn query_label_uses_from_table_not_unrelated_sidebar() {
        assert_eq!(
            query_source_label("SELECT id, name, value, group_name FROM items WHERE id <= 100"),
            "items"
        );
        assert_eq!(query_source_label("select * from meta"), "meta");
        assert_eq!(
            query_source_label("SELECT * FROM \"items\" LIMIT 10"),
            "items"
        );
        assert_eq!(query_source_label("SELECT 1"), "查询结果");
        assert_eq!(
            query_source_label("SELECT * FROM (SELECT 1) AS q"),
            "查询结果"
        );
    }

    #[test]
    fn status_for_query_tab_does_not_use_sidebar_table() {
        // Desktop bug: sidebar was on meta, query was SELECT … FROM items,
        // tab/table showed 查询结果, status still said meta.
        let text = status_left(&LiveWorkspace::ReadonlyQuery {
            label: query_source_label(
                "SELECT id, name, value, group_name FROM items WHERE id <= 100",
            ),
            page: "1–50 / 100".into(),
        });
        assert_eq!(text, "数据库 · 只读查询 · items · 1–50 / 100");
        assert!(!text.contains("meta"), "{text}");
    }

    #[test]
    fn status_for_table_browse_uses_that_table() {
        let text = status_left(&LiveWorkspace::TableBrowse {
            table: "meta".into(),
            page: "1–20 / 20".into(),
        });
        assert_eq!(text, "数据库 · 表浏览 · meta · 1–20 / 20");
    }

    #[test]
    fn terminal_status_does_not_mention_database_tables() {
        let text = status_left(&LiveWorkspace::Terminal {
            ssh_label: "已连接".into(),
            alt_screen: false,
            cols: 120,
            rows: 40,
            scroll_back: 0,
            pty_gate: String::new(),
        });
        assert_eq!(
            text,
            "已连接 · Local PTY Ready · 本机终端 · 已连接 · 120×40"
        );
        let scrolled = status_left(&LiveWorkspace::Terminal {
            ssh_label: "已连接".into(),
            alt_screen: false,
            cols: 120,
            rows: 40,
            scroll_back: 12,
            pty_gate: " · 命令运行中".into(),
        });
        assert_eq!(
            scrolled,
            "已连接 · Local PTY Ready · 本机终端 · 已连接 · 命令运行中 · 历史上滚 12 行 · 120×40"
        );
        assert!(!text.contains("items") && !text.contains("meta"), "{text}");
    }
}
