//! Chronological document, owned by one TerminalSession (therefore one TabId).
//! Frozen blocks are *real VT cells*, not shell-looking labels or tool-result text.
//! Only the mutable suffix is a focusable PTY. Its height is content-derived;
//! its PTY geometry is measured by the outer viewport, never by that suffix.
use omnipanel_app_core::TerminalSnapshot;

#[derive(Clone)]
pub enum DocumentBlock {
    Pty(TerminalSnapshot),
    Ai(usize),
    Followup(usize),
}

#[derive(Default)]
pub struct TerminalDocument {
    pub blocks: Vec<DocumentBlock>,
    pub selection: std::rc::Rc<std::cell::RefCell<crate::selection::DocumentSelection>>,
    pub scroll_metrics: std::rc::Rc<std::cell::Cell<Option<(i32, i32)>>>,
    live_start: usize,
    prompt_insertion: Option<usize>,
}

impl TerminalDocument {
    pub fn live_start(&self) -> usize {
        self.live_start
    }

    pub fn live(&self, full: &TerminalSnapshot) -> TerminalSnapshot {
        slice(
            full,
            self.live_start
                .saturating_sub(full.line_base)
                .min(full.cursor_row),
            used_rows(full),
            true,
        )
    }

    /// Commit all completed lines, retaining the real editable cursor line.
    /// No PTY reset/clear is issued to achieve a visual split.
    pub fn freeze(&mut self, full: &TerminalSnapshot) {
        self.selection.borrow_mut().clear();
        self.selection.borrow_mut().geometry.clear();
        let end = full.cursor_row.min(full.cells.len());
        let start = self.live_start.saturating_sub(full.line_base).min(end);
        if end > start {
            self.blocks
                .push(DocumentBlock::Pty(slice(full, start, end, false)));
        }
        self.live_start = full.line_base + end;
    }

    pub fn begin_ai(&mut self, full: &TerminalSnapshot, turn: usize) {
        self.freeze(full);
        // Snapshot the *actual* shell line at the semantic boundary, before
        // AI cards. The mutable cursor line remains the real PTY suffix; it
        // will echo any approved command below the card when bytes arrive.
        if full.cursor_row < full.cells.len() {
            self.blocks.push(DocumentBlock::Pty(slice(
                full,
                full.cursor_row,
                full.cursor_row + 1,
                false,
            )));
        }
        self.blocks.push(DocumentBlock::Ai(turn));
    }

    /// Readline renders bracketed-paste's active region with real inverse SGR.
    /// Never fossilize that transient input display before Ctrl+U is processed.
    pub fn begin_ai_after_line_clear(&mut self, full: &TerminalSnapshot, turn: usize) {
        self.freeze(full);
        self.prompt_insertion = Some(self.blocks.len());
        self.blocks.push(DocumentBlock::Ai(turn));
    }

    /// Called only after the prompt tracker observes the actual cleared line.
    pub fn capture_cleared_prompt(&mut self, full: &TerminalSnapshot) {
        let Some(index) = self.prompt_insertion.take() else {
            return;
        };
        if full.cursor_row < full.cells.len() {
            self.blocks.insert(
                index,
                DocumentBlock::Pty(slice(full, full.cursor_row, full.cursor_row + 1, false)),
            );
        }
    }

    pub fn followup(&mut self, full: &TerminalSnapshot, turn: usize) {
        if self
            .blocks
            .iter()
            .any(|b| matches!(b, DocumentBlock::Followup(i) if *i == turn))
        {
            return;
        }
        self.freeze(full);
        self.blocks.push(DocumentBlock::Followup(turn));
    }

    /// On resize the VT may reflow; archived blocks stay immutable. Re-anchor
    /// the mutable suffix to its actual cursor instead of stale grid indexes.
    pub fn reanchor(&mut self, full: &TerminalSnapshot) {
        self.selection.borrow_mut().clear();
        self.selection.borrow_mut().geometry.clear();
        self.live_start = full.line_base + full.cursor_row;
    }
}

/// Reflow immutable source cells for the current viewport, without rewriting
/// history or joining hard line breaks. Never used for busy/TUI grids or input.
pub fn reflow_history(source: &TerminalSnapshot, cols: usize) -> TerminalSnapshot {
    use omnipanel_app_core::VtCell;
    let cols = cols.max(2);
    let mut result = source.clone();
    result.cells.clear();
    result.wrapped.clear();
    let mut logical = Vec::<VtCell>::new();
    let emit = |logical: &mut Vec<VtCell>, result: &mut TerminalSnapshot| {
        let mut row = Vec::new();
        let mut width = 0;
        for cell in logical.drain(..) {
            let w = if cell.wide { 2 } else { 1 };
            if width + w > cols && !row.is_empty() {
                result.cells.push(std::mem::take(&mut row));
                result.wrapped.push(true);
                width = 0;
            }
            row.push(cell);
            width += w;
        }
        result.cells.push(row);
        result.wrapped.push(false);
    };
    for (idx, cells) in source.cells.iter().enumerate() {
        let wrapped = source.wrapped.get(idx).copied().unwrap_or(false);
        let mut row = cells.clone();
        if !wrapped {
            while row
                .last()
                .is_some_and(|c| c.ch == ' ' && c.combining.is_empty() && c.bg.to_u32() == 0xffffff)
            {
                row.pop();
            }
        }
        logical.extend(row);
        if !wrapped {
            emit(&mut logical, &mut result);
        }
    }
    if !logical.is_empty() {
        emit(&mut logical, &mut result);
    }
    result.rows = result.cells.len();
    result.cols = cols;
    result.lines = result
        .cells
        .iter()
        .map(|r| {
            let mut text = String::new();
            for cell in r {
                cell.append_text(&mut text);
            }
            text
        })
        .collect();
    result.cursor_visible = false;
    result
}

fn used_rows(s: &TerminalSnapshot) -> usize {
    s.lines
        .iter()
        .rposition(|l| !l.trim_end().is_empty())
        .map_or(1, |r| r + 1)
        .max(s.cursor_row + 1)
        .min(s.cells.len())
}

fn slice(s: &TerminalSnapshot, start: usize, end: usize, cursor: bool) -> TerminalSnapshot {
    let mut out = s.clone();
    let end = end.max(start).min(s.cells.len());
    out.cells = s.cells[start..end].to_vec();
    out.lines = s.lines[start..end].to_vec();
    out.wrapped = s.wrapped[start..end].to_vec();
    out.rows = end - start;
    out.line_base = s.line_base + start;
    out.cursor_row = s.cursor_row.saturating_sub(start);
    out.cursor_visible = cursor && s.cursor_visible && out.cursor_row < out.rows;
    out.display_offset = 0;
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use omnipanel_app_core::VtTerminal;

    #[test]
    fn combining_and_cjk_boundary_survive_archive_reflow_without_phantom_space() {
        let mut vt = VtTerminal::new(6, 6);
        vt.advance("abcde中A\u{301}\r\nmvp$ ".as_bytes());
        let mut doc = TerminalDocument::default();
        doc.freeze(&vt.document_snapshot());
        let DocumentBlock::Pty(original) = &doc.blocks[0] else {
            panic!()
        };
        assert_eq!(reflow_history(original, 30).lines, ["abcde中A\u{301}"]);
    }

    #[test]
    fn history_reflows_from_original_soft_wraps_and_keeps_colors_and_hard_breaks() {
        let mut vt = VtTerminal::new(12, 6);
        vt.advance(b"\x1b[31mabcdefghijklmnop\x1b[0m\r\nHARD\r\nmvp$ ");
        let mut doc = TerminalDocument::default();
        doc.freeze(&vt.document_snapshot());
        let DocumentBlock::Pty(original) = &doc.blocks[0] else {
            panic!()
        };
        let narrow = reflow_history(original, 8);
        assert_eq!(narrow.lines, ["abcdefgh", "ijklmnop", "HARD"]);
        assert!(narrow.cells[0].iter().all(|c| c.fg.to_u32() == 0xb42318));
        let wide = reflow_history(original, 30);
        assert_eq!(wide.lines, ["abcdefghijklmnop", "HARD"]);
        assert_eq!(
            original.cols, 12,
            "immutable history source must not be overwritten on resize"
        );
    }

    #[test]
    fn readline_paste_inverse_is_not_frozen_as_historical_output() {
        let mut vt = VtTerminal::new(80, 24);
        vt.advance("mvp$ \x1b[7m请连续执行两条夹具命令\x1b[27m".as_bytes());
        let mut doc = TerminalDocument::default();
        doc.begin_ai_after_line_clear(&vt.document_snapshot(), 0);
        assert!(matches!(doc.blocks[0], DocumentBlock::Ai(0)));
        vt.advance(b"\r\x1b[Kmvp$ ");
        doc.capture_cleared_prompt(&vt.document_snapshot());
        let DocumentBlock::Pty(ref prompt) = doc.blocks[0] else {
            panic!()
        };
        assert_eq!(prompt.plain_text().trim(), "mvp$");
        assert!(prompt.cells[0].iter().all(|c| c.bg.to_u32() == 0xffffff));
        assert!(!prompt.cursor_visible);
        assert!(matches!(doc.blocks[1], DocumentBlock::Ai(0)));
    }

    #[test]
    fn saturated_history_does_not_hide_new_command_output() {
        let mut vt = VtTerminal::new_with_history(40, 6, 8);
        for i in 0..30 {
            vt.advance(format!("line-{i}\r\n").as_bytes());
        }
        vt.advance(b"mvp$ ");
        let mut doc = TerminalDocument::default();
        doc.begin_ai(&vt.document_snapshot(), 0);
        let base = vt.document_snapshot().line_base;
        vt.advance(b"echo AFTER-CAP\r\nAFTER-CAP\r\nmvp$ ");
        let full = vt.document_snapshot();
        assert!(full.line_base > base);
        assert!(doc.live(&full).plain_text().contains("AFTER-CAP"));
        doc.followup(&full, 0);
        let DocumentBlock::Pty(ref output) = doc.blocks[3] else {
            panic!("new output must precede followup")
        };
        assert!(output.plain_text().contains("AFTER-CAP"));
        assert_eq!(doc.live(&full).rows, 1);
        assert_eq!(vt.history_len(), 8);
    }

    #[test]
    fn document_is_content_sized_and_interleaves_real_output() {
        let mut vt = VtTerminal::new(80, 37);
        vt.advance(b"mvp$ ");
        let mut doc = TerminalDocument::default();
        assert_eq!(doc.live(&vt.document_snapshot()).rows, 1);
        doc.begin_ai(&vt.document_snapshot(), 0);
        vt.advance(b"echo REAL\r\nREAL\r\nmvp$ ");
        doc.followup(&vt.document_snapshot(), 0);
        doc.begin_ai(&vt.document_snapshot(), 1);
        assert!(matches!(doc.blocks[1], DocumentBlock::Ai(0)));
        let DocumentBlock::Pty(ref output) = doc.blocks[2] else {
            panic!("real output missing")
        };
        assert_eq!(output.lines.len(), 2);
        assert!(output.plain_text().contains("REAL"));
        assert!(matches!(doc.blocks[3], DocumentBlock::Followup(0)));
        assert!(matches!(doc.blocks[5], DocumentBlock::Ai(1)));
        assert_eq!(doc.live(&vt.document_snapshot()).rows, 1);
        assert_eq!(vt.snapshot().rows, 37, "content sizing must not resize PTY");
    }

    #[test]
    fn history_is_not_lost_at_viewport_boundary_or_shared_between_tabs() {
        let mut vt = VtTerminal::new(40, 6);
        for i in 0..25 {
            vt.advance(format!("line-{i}\r\n").as_bytes());
        }
        vt.advance(b"mvp$ ");
        let mut a = TerminalDocument::default();
        a.begin_ai(&vt.document_snapshot(), 0);
        let DocumentBlock::Pty(ref output) = a.blocks[0] else {
            panic!()
        };
        assert!(output.plain_text().contains("line-0"));
        assert!(output.plain_text().contains("line-24"));
        let b = TerminalDocument::default();
        assert!(b.blocks.is_empty());
    }
}
