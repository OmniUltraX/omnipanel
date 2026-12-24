//! VT 解析与网格快照：alacritty_terminal 0.26.0（Apache-2.0）。
//! 不包含任何 Zed GPL 代码。
//!
//! 本轮补充：ANSI 16 色 / 256 色 / 真彩色单元格、滚动历史、选区文本提取。
//! 中文宽字符在 VT 层按 WIDE_CHAR 占两列并跳过 spacer。IME 合成/上屏未在本层验证。

use alacritty_terminal::event::{Event, EventListener};
use alacritty_terminal::grid::{Dimensions, Scroll};
use alacritty_terminal::index::{Column, Line, Point};
use alacritty_terminal::term::cell::Flags;
use alacritty_terminal::term::{Config, Term, TermMode};
use alacritty_terminal::vte::ansi::{Color, NamedColor, Processor, Rgb as AnsiRgb};

/// Scrollback lines kept in addition to the visible screen.
pub const DEFAULT_HISTORY_LINES: usize = 2000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rgb {
    pub r: u8,
    pub g: u8,
    pub b: u8,
}

impl Rgb {
    pub const fn new(r: u8, g: u8, b: u8) -> Self {
        Self { r, g, b }
    }

    pub const fn to_u32(self) -> u32 {
        ((self.r as u32) << 16) | ((self.g as u32) << 8) | (self.b as u32)
    }
}

/// Light paper palette. Named defaults must match the shell, not just its div.
pub const DEFAULT_FG: Rgb = Rgb::new(0x1d, 0x1d, 0x1f);
pub const DEFAULT_BG: Rgb = Rgb::new(0xff, 0xff, 0xff);

/// Xterm 16-color palette (0-7 normal, 8-15 bright).
pub const ANSI_16: [Rgb; 16] = [
    Rgb::new(0x20, 0x24, 0x2a),
    Rgb::new(0xb4, 0x23, 0x18),
    Rgb::new(0x17, 0x6b, 0x38),
    Rgb::new(0x91, 0x5c, 0x00),
    Rgb::new(0x00, 0x59, 0xc4),
    Rgb::new(0x89, 0x2c, 0x9b),
    Rgb::new(0x00, 0x69, 0x7a),
    Rgb::new(0x68, 0x6d, 0x76),
    Rgb::new(0x57, 0x60, 0x6a),
    Rgb::new(0xd0, 0x32, 0x28),
    Rgb::new(0x1b, 0x7c, 0x42),
    Rgb::new(0xa3, 0x69, 0x00),
    Rgb::new(0x16, 0x6b, 0xd5),
    Rgb::new(0x9c, 0x3f, 0xb1),
    Rgb::new(0x00, 0x7c, 0x91),
    Rgb::new(0x83, 0x89, 0x91),
];

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VtCell {
    pub ch: char,
    pub combining: Vec<char>,
    pub wide: bool,
    /// SGR bold/italic/underline/strike flags (not terminal column widths).
    pub styles: u8,
    pub fg: Rgb,
    pub bg: Rgb,
}

impl VtCell {
    pub fn append_text(&self, output: &mut String) {
        output.push(self.ch);
        output.extend(self.combining.iter().copied());
    }
    pub fn space() -> Self {
        Self {
            ch: ' ',
            styles: 0,
            combining: Vec::new(),
            wide: false,
            fg: DEFAULT_FG,
            bg: DEFAULT_BG,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[allow(dead_code)]
pub struct GridPos {
    pub col: usize,
    pub line: i32,
}

#[derive(Clone, Debug)]
pub struct TerminalSnapshot {
    pub cols: usize,
    pub rows: usize,
    /// Monotonic coordinate of the first retained primary document line.
    pub line_base: usize,
    pub cursor_col: usize,
    pub cursor_row: usize,
    pub lines: Vec<String>,
    pub cells: Vec<Vec<VtCell>>,
    /// Alacritty soft-wrap marker; hard newlines must not be joined on resize.
    pub wrapped: Vec<bool>,
    pub cursor_visible: bool,
    /// CSI ?1047/1049 备用屏是否激活。退出 top 后若此项为 false 且主缓冲恢复，属预期。
    pub alt_screen: bool,
    /// How many history lines the viewport is scrolled up (0 = follow bottom).
    pub display_offset: usize,
    /// Invisible history currently stored (not counting the visible screen).
    pub history_len: usize,
}

impl TerminalSnapshot {
    pub fn plain_text(&self) -> String {
        self.lines
            .iter()
            .map(|l| l.trim_end().to_string())
            .collect::<Vec<_>>()
            .join("\n")
    }

    pub fn at_bottom(&self) -> bool {
        self.display_offset == 0
    }
}

/// Inclusive-range text extraction from a viewport snapshot, in cell columns/rows.
/// Wide spacers are already omitted from `cells`; columns here are string/cell indices
/// after spacer skip, so this is "grid column" as stored in the snapshot rows.
pub fn extract_selected_text(
    cells: &[Vec<VtCell>],
    start: (usize, usize),
    end: (usize, usize),
) -> String {
    let (mut c1, mut r1) = start;
    let (mut c2, mut r2) = end;
    if (r1, c1) > (r2, c2) {
        std::mem::swap(&mut c1, &mut c2);
        std::mem::swap(&mut r1, &mut r2);
    }
    let mut out = String::new();
    for (row_idx, row) in cells.iter().enumerate() {
        if row_idx < r1 || row_idx > r2 {
            continue;
        }
        let from = if row_idx == r1 { c1.min(row.len()) } else { 0 };
        let to = if row_idx == r2 {
            c2.saturating_add(1).min(row.len())
        } else {
            row.len()
        };
        if !out.is_empty() {
            out.push('\n');
        }
        for cell in &row[from..to] {
            if cell.ch != '\0' {
                cell.append_text(&mut out);
            }
        }
    }
    out.trim_end().to_string()
}

#[derive(Clone, Copy)]
struct TermSize {
    columns: usize,
    screen_lines: usize,
    history: usize,
}

impl Dimensions for TermSize {
    fn total_lines(&self) -> usize {
        self.screen_lines.saturating_add(self.history)
    }
    fn screen_lines(&self) -> usize {
        self.screen_lines
    }
    fn columns(&self) -> usize {
        self.columns
    }
}

#[derive(Clone, Default)]
struct Listener;

impl EventListener for Listener {
    fn send_event(&self, _event: Event) {}
}

pub struct VtTerminal {
    term: Term<Listener>,
    parser: Processor,
    size: TermSize,
    document_line_base: usize,
    scratch_history_limit: usize,
}

impl VtTerminal {
    pub fn new(cols: usize, rows: usize) -> Self {
        Self::new_with_history(cols, rows, DEFAULT_HISTORY_LINES)
    }

    pub fn new_with_history(cols: usize, rows: usize, history: usize) -> Self {
        let size = TermSize {
            columns: cols.max(2),
            screen_lines: rows.max(2),
            history,
        };
        let mut config = Config::default();
        config.scrolling_history = history;
        let term = Term::new(config, &size, Listener);
        Self {
            term,
            parser: Processor::new(),
            size,
            document_line_base: 0,
            scratch_history_limit: history,
        }
    }

    pub fn history_limit(&self) -> usize {
        self.size.history
    }

    /// Cap primary-grid scrollback to `history` lines. Alt-screen is not given
    /// extra history; the cap is remembered and applied to the primary buffer
    /// (alacritty set_options updates primary history even while alt is active).
    pub fn set_history_limit(&mut self, history: usize) {
        let history = history.max(1);
        self.size.history = history;
        if !self.alt_screen() {
            let excess = self
                .term
                .grid()
                .history_size()
                .saturating_sub(history);
            self.document_line_base = self.document_line_base.saturating_add(excess);
            let mut config = Config::default();
            config.scrolling_history = history;
            self.term.set_options(config);
            self.scratch_history_limit = history;
        }
    }

    pub fn resize(&mut self, cols: usize, rows: usize) {
        self.size.columns = cols.max(2);
        self.size.screen_lines = rows.max(2);
        self.term.resize(self.size);
    }

    pub fn advance(&mut self, bytes: &[u8]) {
        if bytes.is_empty() {
            return;
        }
        // Let this finite parser batch retain its evictions temporarily, then
        // count them exactly before restoring the bounded history. Guessing
        // from cursor movement fails once the configured history ring is saturated.
        // A CSI scroll is capped at screen_lines per parsed instruction, so
        // bytes * screen_lines is an upper bound; capacity is allocated lazily.
        let limit = self
            .size
            .history
            .saturating_add(bytes.len().saturating_mul(self.size.screen_lines));
        self.scratch_history_limit = self.scratch_history_limit.max(limit);
        let mut config = Config::default();
        config.scrolling_history = self.scratch_history_limit;
        // set_options updates the PRIMARY history even while alt-screen owns
        // the active grid; never give top/vim an artificial scrollback.
        self.term.set_options(config);
        self.parser.advance(&mut self.term, bytes);
        if !self.alt_screen() {
            let excess = self
                .term
                .grid()
                .history_size()
                .saturating_sub(self.size.history);
            self.document_line_base = self.document_line_base.saturating_add(excess);
            let mut config = Config::default();
            config.scrolling_history = self.size.history;
            self.term.set_options(config);
            self.scratch_history_limit = self.size.history;
        }
    }

    pub fn scroll_delta(&mut self, delta: i32) {
        if delta != 0 {
            self.term.scroll_display(Scroll::Delta(delta));
        }
    }

    pub fn scroll_to_bottom(&mut self) {
        self.term.scroll_display(Scroll::Bottom);
    }

    pub fn display_offset(&self) -> usize {
        self.term.grid().display_offset()
    }

    pub fn history_len(&self) -> usize {
        self.term.grid().history_size()
    }

    pub fn snapshot(&self) -> TerminalSnapshot {
        self.snapshot_range(false, 0)
    }

    /// Primary grid plus retained scrollback in chronological order, independent
    /// of the VT display offset. Used by TerminalDocument, never for alt-screen.
    pub fn document_snapshot(&self) -> TerminalSnapshot {
        self.snapshot_range(true, 0)
    }

    /// Only materialize the mutable suffix; archived cells need not be copied
    /// on every keystroke. `first_line` is a monotonic document coordinate.
    pub fn document_snapshot_from(&self, first_line: usize) -> TerminalSnapshot {
        self.snapshot_range(true, first_line)
    }

    fn snapshot_range(&self, document: bool, first_line: usize) -> TerminalSnapshot {
        let grid = self.term.grid();
        let history = if document && !self.term.mode().contains(TermMode::ALT_SCREEN) {
            grid.history_size()
        } else {
            0
        };
        let skip = if document && !self.alt_screen() {
            first_line
                .saturating_sub(self.document_line_base)
                .min(history + grid.cursor.point.line.0.max(0) as usize)
        } else {
            0
        };
        let rows = self.size.screen_lines() + history - skip;
        let cols = self.size.columns();
        let display_offset = if document {
            history
        } else {
            grid.display_offset()
        };
        let start = Line(-(display_offset as i32) + skip as i32);
        let mut lines = Vec::with_capacity(rows);
        let mut cells = Vec::with_capacity(rows);
        let mut wrapped = Vec::with_capacity(rows);
        for row in 0..rows {
            let line_idx = start + row;
            wrapped.push(
                grid[line_idx][Column(cols - 1)]
                    .flags
                    .contains(Flags::WRAPLINE),
            );
            let mut line = String::with_capacity(cols);
            let mut row_cells = Vec::with_capacity(cols);
            for col in 0..cols {
                let cell = &grid[line_idx][Column(col)];
                if cell
                    .flags
                    .intersects(Flags::WIDE_CHAR_SPACER | Flags::LEADING_WIDE_CHAR_SPACER)
                {
                    continue;
                }
                let ch = if cell.c == '\0' { ' ' } else { cell.c };
                let wide = cell.flags.contains(Flags::WIDE_CHAR);
                let mut fg = resolve_color(cell.fg);
                let mut bg = resolve_color(cell.bg);
                if cell.flags.contains(Flags::INVERSE) {
                    std::mem::swap(&mut fg, &mut bg);
                }
                let combining = cell.zerowidth().unwrap_or_default().to_vec();
                line.push(ch);
                line.extend(combining.iter().copied());
                row_cells.push(VtCell {
                    ch,
                    combining,
                    wide,
                    styles: u8::from(cell.flags.contains(Flags::BOLD))
                        | (u8::from(cell.flags.contains(Flags::ITALIC)) << 1)
                        | (u8::from(cell.flags.intersects(Flags::ALL_UNDERLINES)) << 2)
                        | (u8::from(cell.flags.contains(Flags::STRIKEOUT)) << 3),
                    fg,
                    bg,
                });
            }
            lines.push(line);
            cells.push(row_cells);
        }
        let cursor: Point = grid.cursor.point;
        let cursor_row =
            usize::try_from(cursor.line.0 + display_offset as i32 - skip as i32).unwrap_or(0);
        TerminalSnapshot {
            cols,
            rows,
            line_base: if self.alt_screen() {
                0
            } else if document {
                self.document_line_base + skip
            } else {
                self.document_line_base + grid.history_size().saturating_sub(display_offset)
            },
            cursor_col: cursor.column.0,
            cursor_row,
            lines,
            cells,
            wrapped,
            cursor_visible: self.term.mode().contains(TermMode::SHOW_CURSOR),
            alt_screen: self.term.mode().contains(TermMode::ALT_SCREEN),
            display_offset,
            history_len: grid.history_size(),
        }
    }

    pub fn size(&self) -> (usize, usize) {
        (self.size.columns(), self.size.screen_lines())
    }

    pub fn alt_screen(&self) -> bool {
        self.term.mode().contains(TermMode::ALT_SCREEN)
    }

    /// DEC 2004: when set, pasted text should be wrapped with CSI 200~/201~.
    pub fn bracketed_paste(&self) -> bool {
        self.term.mode().contains(TermMode::BRACKETED_PASTE)
    }
}

pub fn resolve_color(color: Color) -> Rgb {
    match color {
        Color::Spec(AnsiRgb { r, g, b }) => Rgb::new(r, g, b),
        Color::Named(name) => named_to_rgb(name),
        Color::Indexed(idx) => indexed_to_rgb(idx),
    }
}

fn named_to_rgb(name: NamedColor) -> Rgb {
    match name {
        NamedColor::Black => ANSI_16[0],
        NamedColor::Red => ANSI_16[1],
        NamedColor::Green => ANSI_16[2],
        NamedColor::Yellow => ANSI_16[3],
        NamedColor::Blue => ANSI_16[4],
        NamedColor::Magenta => ANSI_16[5],
        NamedColor::Cyan => ANSI_16[6],
        NamedColor::White => ANSI_16[7],
        NamedColor::BrightBlack => ANSI_16[8],
        NamedColor::BrightRed => ANSI_16[9],
        NamedColor::BrightGreen => ANSI_16[10],
        NamedColor::BrightYellow => ANSI_16[11],
        NamedColor::BrightBlue => ANSI_16[12],
        NamedColor::BrightMagenta => ANSI_16[13],
        NamedColor::BrightCyan => ANSI_16[14],
        NamedColor::BrightWhite => ANSI_16[15],
        NamedColor::Foreground
        | NamedColor::BrightForeground
        | NamedColor::DimForeground
        | NamedColor::Cursor => DEFAULT_FG,
        NamedColor::Background => DEFAULT_BG,
        NamedColor::DimBlack => ANSI_16[0],
        NamedColor::DimRed => ANSI_16[1],
        NamedColor::DimGreen => ANSI_16[2],
        NamedColor::DimYellow => ANSI_16[3],
        NamedColor::DimBlue => ANSI_16[4],
        NamedColor::DimMagenta => ANSI_16[5],
        NamedColor::DimCyan => ANSI_16[6],
        NamedColor::DimWhite => ANSI_16[7],
    }
}

fn indexed_to_rgb(idx: u8) -> Rgb {
    match idx {
        0..=15 => ANSI_16[idx as usize],
        16..=231 => {
            let n = idx - 16;
            let ramp = |v: u8| -> u8 {
                if v == 0 {
                    0
                } else {
                    55 + 40 * v
                }
            };
            Rgb::new(ramp(n / 36), ramp((n / 6) % 6), ramp(n % 6))
        }
        232..=255 => {
            let y = 8 + (idx - 232) * 10;
            Rgb::new(y, y, y)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn light_defaults_are_resolved_in_cells_not_just_container() {
        let mut vt = VtTerminal::new(20, 37);
        vt.advance(b"mvp$ \x1b[31mred\x1b[0m normal");
        let snap = vt.snapshot();
        assert_eq!(DEFAULT_BG.to_u32(), 0xffffff);
        assert_eq!(snap.cells[0][0].fg, DEFAULT_FG);
        assert_eq!(snap.cells[0][0].bg, DEFAULT_BG);
        assert_eq!(
            snap.cells[36][0].bg, DEFAULT_BG,
            "blank cells must not paint black"
        );
        assert_eq!(snap.cells[0][5].fg, ANSI_16[1]);
        assert_eq!(
            snap.cells[0][9].fg, DEFAULT_FG,
            "SGR reset returns to dark text"
        );
        assert!(ANSI_16[2].g < 150, "green stays readable on white");
    }

    #[test]
    fn document_snapshot_ignores_display_offset_and_retains_real_history() {
        let mut vt = VtTerminal::new(20, 6);
        for i in 0..30 {
            vt.advance(format!("real-{i}\r\n").as_bytes());
        }
        let bottom = vt.document_snapshot().plain_text();
        assert!(bottom.contains("real-0"));
        vt.scroll_delta(10);
        assert_eq!(bottom, vt.document_snapshot().plain_text());
        vt.advance(b"\x1b[?1049hTOP");
        assert_eq!(vt.document_snapshot().rows, 6);
        assert!(vt.document_snapshot().alt_screen);
        vt.advance(b"\x1b[?1049l");
        assert!(vt.document_snapshot().plain_text().contains("real-0"));
    }

    #[test]
    fn ansi_16_and_truecolor_set_fg_and_bg() {
        let mut vt = VtTerminal::new(40, 6);
        // red fg (31), blue bg (44), then truecolor fg and bg.
        vt.advance(b"\x1b[31;44mRED\x1b[0m ");
        vt.advance(b"\x1b[38;2;10;20;30m\x1b[48;2;200;150;100mTC\x1b[0m");
        let snap = vt.snapshot();
        let row = &snap.cells[0];
        assert_eq!(row[0].ch, 'R');
        assert_eq!(row[0].fg, ANSI_16[1]);
        assert_eq!(row[0].bg, ANSI_16[4]);
        assert_eq!(row[1].ch, 'E');
        assert_eq!(row[1].fg, ANSI_16[1]);
        // "RED " then "TC"
        let t_idx = snap.lines[0].find('T').expect("truecolor T");
        assert_eq!(row[t_idx].fg, Rgb::new(10, 20, 30), "{:?}", row[t_idx]);
        assert_eq!(row[t_idx].bg, Rgb::new(200, 150, 100));
        assert_eq!(row[t_idx + 1].ch, 'C');
    }

    #[test]
    fn scroll_history_and_return_to_bottom() {
        let mut vt = VtTerminal::new_with_history(20, 5, 50);
        for i in 0..20 {
            vt.advance(format!("LINE-{i:02}\r\n").as_bytes());
        }
        let bottom = vt.snapshot();
        assert_eq!(bottom.display_offset, 0);
        assert!(
            bottom.plain_text().contains("LINE-19"),
            "{}",
            bottom.plain_text()
        );
        assert!(
            !bottom.plain_text().contains("LINE-00"),
            "{}",
            bottom.plain_text()
        );
        assert!(vt.history_len() > 0);

        vt.scroll_delta(20);
        let mid = vt.snapshot();
        assert!(
            mid.display_offset > 0,
            "display_offset={}",
            mid.display_offset
        );
        assert!(
            mid.plain_text().contains("LINE-00") || mid.plain_text().contains("LINE-01"),
            "expected early history after scroll: {}",
            mid.plain_text()
        );

        vt.scroll_to_bottom();
        let back = vt.snapshot();
        assert_eq!(back.display_offset, 0);
        assert!(
            back.plain_text().contains("LINE-19"),
            "{}",
            back.plain_text()
        );
    }

    #[test]
    fn selection_extracts_visible_text() {
        let cells = vec![
            vec![
                VtCell {
                    styles: 0,
                    combining: Vec::new(),
                    ch: 'A',
                    wide: false,
                    fg: DEFAULT_FG,
                    bg: DEFAULT_BG,
                },
                VtCell {
                    styles: 0,
                    combining: Vec::new(),
                    ch: 'B',
                    wide: false,
                    fg: DEFAULT_FG,
                    bg: DEFAULT_BG,
                },
                VtCell {
                    styles: 0,
                    combining: Vec::new(),
                    ch: 'C',
                    wide: false,
                    fg: DEFAULT_FG,
                    bg: DEFAULT_BG,
                },
            ],
            vec![
                VtCell {
                    styles: 0,
                    combining: Vec::new(),
                    ch: 'D',
                    wide: false,
                    fg: DEFAULT_FG,
                    bg: DEFAULT_BG,
                },
                VtCell {
                    styles: 0,
                    combining: Vec::new(),
                    ch: 'E',
                    wide: false,
                    fg: DEFAULT_FG,
                    bg: DEFAULT_BG,
                },
                VtCell {
                    styles: 0,
                    combining: Vec::new(),
                    ch: 'F',
                    wide: false,
                    fg: DEFAULT_FG,
                    bg: DEFAULT_BG,
                },
            ],
        ];
        assert_eq!(extract_selected_text(&cells, (1, 0), (1, 1)), "BC\nDE");
        assert_eq!(extract_selected_text(&cells, (0, 0), (2, 0)), "ABC");
    }

    #[test]
    fn wide_cjk_char_takes_two_columns_and_is_marked() {
        let mut vt = VtTerminal::new(10, 4);
        vt.advance("中".as_bytes());
        let snap = vt.snapshot();
        let row = &snap.cells[0];
        // One wide cell plus skipped spacer means the first stored cell is 中 and wide=true.
        assert_eq!(row[0].ch, '中');
        assert!(row[0].wide, "{:?}", row[0]);
        // Next stored cell should be the column after the spacer (index 1 in cells, col 2 on grid).
        // Snapshot skips spacer, so cells.len() is cols-1 if one wide char present...
        // actually 10 cols: 中 + spacer + 8 spaces -> 9 stored cells.
        assert!(
            row.len() < snap.cols,
            "spacer skipped: {} vs {}",
            row.len(),
            snap.cols
        );
        assert!(!snap.lines[0].contains('\0'));
    }

    /// Honest IME note: this test only covers VT wide-character cell flags,
    /// not IME composition or commit. Do not treat it as IME verification.
    #[test]
    fn ime_is_not_claimed_by_wide_char_coverage() {
        assert!(!cfg!(feature = "ime-verified"));
    }
}

#[cfg(test)]
mod font_attribute_tests {
    use super::*;
    #[test]
    fn sgr_font_attributes_reset_without_changing_cells_or_columns() {
        let mut vt = VtTerminal::new(40, 2);
        vt.advance(b"\x1b[1;3;4;9mAB\x1b[0mCD");
        let s = vt.snapshot();
        assert_eq!(s.cells[0][0].styles, 15);
        assert_eq!(s.cells[0][1].styles, 15);
        assert_eq!(s.cells[0][2].styles, 0);
        assert_eq!(s.cursor_col, 4);
    }
    #[test]
    fn set_history_limit_trims_real_primary_scrollback() {
        let mut vt = VtTerminal::new_with_history(20, 5, 80);
        for i in 0..40 {
            vt.advance(format!("LINE{i:02}\r\n").as_bytes());
        }
        assert!(vt.history_len() >= 30, "setup history {}", vt.history_len());
        let before = vt.document_snapshot();
        assert!(before.cells.iter().any(|row| row.iter().any(|c| c.ch == 'L' && {
            let s: String = row.iter().map(|c| c.ch).collect();
            s.contains("LINE00")
        })));
        vt.set_history_limit(8);
        assert_eq!(vt.history_limit(), 8);
        assert!(
            vt.history_len() <= 8,
            "trimmed history {}",
            vt.history_len()
        );
        let after = vt.document_snapshot();
        let text: String = after
            .cells
            .iter()
            .map(|row| row.iter().map(|c| c.ch).collect::<String>())
            .collect();
        assert!(
            !text.contains("LINE00"),
            "oldest primary scrollback must be evicted: {text:?}"
        );
        assert!(text.contains("LINE39"), "latest output must remain: {text:?}");
    }

}
