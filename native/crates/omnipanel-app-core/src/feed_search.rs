//! Official 0.8.58 feed-search matching, adapted to visible native document units.
//! Origin: frontend/src/modules/terminal/{feedSearchModel,feedSearchHighlight,FeedSearchBar}.tsx
//! and TerminalBlockFeed wiring (Ctrl/Mod+F, Enter/Shift+Enter, Escape, kind/failed filters).
//! Native units are what is actually drawn: PTY cell text and visible AI/followup cards.
//! Hidden compact execution details, collapsed thinking, OSC/protocol payloads and the
//! ephemeral alt-screen/TUI grid are not part of the default haystack.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub enum FeedKindFilter {
    #[default]
    All,
    Shell,
    Ai,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FeedSearchFilters {
    pub query: String,
    pub kind: FeedKindFilter,
    pub failed_only: bool,
}

impl Default for FeedSearchFilters {
    fn default() -> Self {
        Self {
            query: String::new(),
            kind: FeedKindFilter::All,
            failed_only: false,
        }
    }
}

impl FeedSearchFilters {
    pub fn is_filtering(&self) -> bool {
        !self.query.trim().is_empty() || self.kind != FeedKindFilter::All || self.failed_only
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum FeedUnitKind {
    Shell,
    Ai,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct VisibleSearchUnit {
    pub id: String,
    pub kind: FeedUnitKind,
    pub failed: bool,
    /// Visible document/card text only. Never OSC, capture payloads or hidden details.
    pub text: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FeedSearchMatch {
    pub unit_id: String,
    /// Inclusive-exclusive character offsets in `unit.text` (Unicode scalars).
    pub start: usize,
    pub end: usize,
}

/// Port of feedSearchHighlight.substringHighlightIndices: case-insensitive,
/// non-overlapping substring matches. Rust uses Unicode scalars, not UTF-16.
pub fn substring_highlight_ranges(text: &str, query: &str) -> Vec<(usize, usize)> {
    let needle: Vec<char> = query.trim().to_lowercase().chars().collect();
    if needle.is_empty() {
        return Vec::new();
    }
    let hay: Vec<char> = text.to_lowercase().chars().collect();
    let mut out = Vec::new();
    let mut i = 0;
    while i + needle.len() <= hay.len() {
        if hay[i..i + needle.len()] == needle[..] {
            out.push((i, i + needle.len()));
            i += needle.len();
        } else {
            i += 1;
        }
    }
    out
}

pub fn unit_passes_filters(unit: &VisibleSearchUnit, filters: &FeedSearchFilters) -> bool {
    if filters.kind == FeedKindFilter::Shell && unit.kind != FeedUnitKind::Shell {
        return false;
    }
    if filters.kind == FeedKindFilter::Ai && unit.kind != FeedUnitKind::Ai {
        return false;
    }
    if filters.failed_only && !unit.failed {
        return false;
    }
    let query = filters.query.trim().to_lowercase();
    if query.is_empty() {
        return true;
    }
    unit.text.to_lowercase().contains(&query)
}

/// Official empty-query behavior: one match per visible unit that passes filters.
/// Non-empty query: one match per actual visible substring occurrence, in document order.
pub fn list_feed_search_matches(
    units: &[VisibleSearchUnit],
    filters: &FeedSearchFilters,
) -> Vec<FeedSearchMatch> {
    let mut out = Vec::new();
    let query = filters.query.trim();
    for unit in units {
        if !unit_passes_filters(unit, filters) {
            continue;
        }
        if query.is_empty() {
            out.push(FeedSearchMatch {
                unit_id: unit.id.clone(),
                start: 0,
                end: 0,
            });
            continue;
        }
        for (start, end) in substring_highlight_ranges(&unit.text, query) {
            out.push(FeedSearchMatch {
                unit_id: unit.id.clone(),
                start,
                end,
            });
        }
    }
    out
}

pub fn wrap_focus_index(index: isize, len: usize) -> Option<usize> {
    if len == 0 {
        return None;
    }
    let n = len as isize;
    Some((((index % n) + n) % n) as usize)
}

/// Map a character span in `plain_text()` onto snapshot cell coordinates.
/// `plain_text` joins `trim_end` rows with `\n`; columns are cell/string indices
/// after the snapshot's already-omitted wide spacers.
pub fn plain_span_cells(lines: &[String], start: usize, end: usize) -> Vec<(usize, usize)> {
    if end <= start {
        return Vec::new();
    }
    let mut cells = Vec::new();
    let mut cursor = 0usize;
    for (row, line) in lines.iter().enumerate() {
        let visible = line.trim_end();
        let len = visible.chars().count();
        let row_start = cursor;
        let row_end = cursor + len;
        let lo = start.max(row_start);
        let hi = end.min(row_end);
        if lo < hi {
            let from = lo - row_start;
            let to = hi - row_start;
            for col in from..to {
                cells.push((row, col));
            }
        }
        cursor = row_end + 1; // the joining newline, except after the last line
        if row + 1 == lines.len() {
            cursor = row_end;
        }
    }
    cells
}

#[cfg(test)]
mod tests {
    use super::*;

    fn unit(id: &str, kind: FeedUnitKind, failed: bool, text: &str) -> VisibleSearchUnit {
        VisibleSearchUnit {
            id: id.into(),
            kind,
            failed,
            text: text.into(),
        }
    }

    #[test]
    fn official_filters_and_empty_query_count_units() {
        let units = [
            unit("s1", FeedUnitKind::Shell, false, "file.txt\n"),
            unit("s2", FeedUnitKind::Shell, true, "boom"),
            unit(
                "a1",
                FeedUnitKind::Ai,
                false,
                "AI 未配置，未发送给模型、未执行命令",
            ),
        ];
        assert!(!FeedSearchFilters::default().is_filtering());
        let all = list_feed_search_matches(&units, &FeedSearchFilters::default());
        assert_eq!(all.len(), 3);
        let failed = list_feed_search_matches(
            &units,
            &FeedSearchFilters {
                failed_only: true,
                ..Default::default()
            },
        );
        assert_eq!(
            failed
                .iter()
                .map(|m| m.unit_id.as_str())
                .collect::<Vec<_>>(),
            ["s2"]
        );
        let ai = list_feed_search_matches(
            &units,
            &FeedSearchFilters {
                kind: FeedKindFilter::Ai,
                ..Default::default()
            },
        );
        assert_eq!(ai.len(), 1);
        assert_eq!(ai[0].unit_id, "a1");
    }

    #[test]
    fn query_counts_visible_occurrences_not_hidden_payloads() {
        let units = [
            unit(
                "pty",
                FeedUnitKind::Shell,
                false,
                "SEARCH-ALPHA\nstuff\nSEARCH-ALPHA",
            ),
            unit("ai", FeedUnitKind::Ai, false, "命令已完成 · 退出码 0"),
        ];
        let matches = list_feed_search_matches(
            &units,
            &FeedSearchFilters {
                query: "search-alpha".into(),
                ..Default::default()
            },
        );
        assert_eq!(matches.len(), 2);
        assert!(matches.iter().all(|m| m.unit_id == "pty"));
        let hidden = list_feed_search_matches(
            &units,
            &FeedSearchFilters {
                query: "CAPTURE-SECRET".into(),
                ..Default::default()
            },
        );
        assert!(hidden.is_empty());
        let notice = list_feed_search_matches(
            &[unit(
                "ai",
                FeedUnitKind::Ai,
                false,
                "AI 未配置，未发送给模型、未执行命令",
            )],
            &FeedSearchFilters {
                query: "未配置".into(),
                kind: FeedKindFilter::Ai,
                failed_only: false,
            },
        );
        assert_eq!(notice.len(), 1);
    }

    #[test]
    fn highlight_and_plain_span_cells_are_case_insensitive() {
        let ranges = substring_highlight_ranges("Hello FILE.txt", "file");
        assert_eq!(ranges, vec![(6, 10)]);
        let lines = vec!["Hello FILE.txt".into()];
        assert_eq!(
            plain_span_cells(&lines, 6, 10),
            vec![(0, 6), (0, 7), (0, 8), (0, 9)]
        );
        assert_eq!(wrap_focus_index(-1, 2), Some(1));
        assert_eq!(wrap_focus_index(2, 2), Some(0));
        assert!(wrap_focus_index(0, 0).is_none());
    }

    #[test]
    fn cjk_occurrence_and_line_mapping() {
        let text = "提示\n历史查找中文";
        let ranges = substring_highlight_ranges(text, "中文");
        assert_eq!(ranges, vec![(7, 9)]); // newline is a scalar in the haystack
        let lines = vec!["提示".into(), "历史查找中文".into()];
        assert_eq!(plain_span_cells(&lines, 7, 9), vec![(1, 4), (1, 5)]);
    }
}
