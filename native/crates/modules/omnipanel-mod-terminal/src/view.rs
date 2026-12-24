use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;
use omnipanel_app_core::{TerminalSnapshot, extract_selected_text};

use crate::keys::{KeyInput, encode_keystroke, is_terminal_paste_key};
use omnipanel_ui::tokens as theme;
use omnipanel_app_core::terminal_settings::{CURSOR_BLINK_HALF_MS, CursorStyle};
use std::time::Duration;

pub struct TerminalView {
    pub snapshot: TerminalSnapshot,
    pub typography: crate::typography::TerminalTypography,
    last_viewport: Option<Bounds<Pixels>>,
    pub full_screen: bool,
    pub document_selection:
        Option<std::rc::Rc<std::cell::RefCell<crate::selection::DocumentSelection>>>,
    pub focus: FocusHandle,
    pub error: Option<SharedString>,
    last_cols: usize,
    last_rows: usize,
    last_bounds: Option<Bounds<Pixels>>,
    selecting: bool,
    selection_anchor: Option<(usize, usize)>,
    /// Inclusive cell indices (col, row) in the current viewport snapshot.
    selection: Option<((usize, usize), (usize, usize))>,
    copied_notice: Option<SharedString>,
    pub search_cells: Vec<(usize, usize)>,
    pub cursor_style: CursorStyle,
    pub cursor_blink: bool,
    pub copy_on_select: bool,
    blink_lit: bool,
    blink_generation: u64,
    pub last_cursor_paint: Option<CursorPaint>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct CursorPaint {
    pub style: CursorStyle,
    pub lit: bool,
    pub width: f32,
    pub height: f32,
    pub x: f32,
    pub y: f32,
}

impl TerminalView {
    pub fn new(snapshot: TerminalSnapshot, cx: &mut Context<Self>) -> Self {
        let mut this = Self {
            last_cols: snapshot.cols,
            last_rows: snapshot.rows,
            snapshot,
            typography: crate::typography::TerminalTypography::resolve(
                &omnipanel_app_core::terminal_settings::TerminalSettings::default(),
                cx,
                false,
            )
            .expect("default terminal font metrics"),
            last_viewport: None,
            full_screen: false,
            document_selection: None,
            focus: cx.focus_handle(),
            error: None,
            last_bounds: None,
            selecting: false,
            selection_anchor: None,
            selection: None,
            copied_notice: None,
            search_cells: Vec::new(),
            cursor_style: CursorStyle::Bar,
            cursor_blink: true,
            copy_on_select: false,
            blink_lit: true,
            blink_generation: 0,
            last_cursor_paint: None,
        };
        this.ensure_blink_timer(cx);
        this
    }

    pub fn measure_viewport(&mut self, bounds: Bounds<Pixels>, cx: &mut Context<Self>) {
        self.last_viewport = Some(bounds);
        let cols = (((bounds.size.width - px(2.0 * theme::SP_2)) / px(self.typography.cell_width))
            .floor() as usize)
            .clamp(20, 400);
        let rows =
            (((bounds.size.height - px(2.0 * theme::SP_2)) / px(self.typography.cell_height))
                .floor() as usize)
                .clamp(6, 200);
        if self.last_cols != cols || self.last_rows != rows {
            eprintln!(
                "[terminal-viewport] width={:?} height={:?} cols={cols} rows={rows}",
                bounds.size.width, bounds.size.height
            );
            self.last_cols = cols;
            self.last_rows = rows;
            cx.emit(TerminalResizeEvent { cols, rows });
        }
    }

    pub fn set_typography(
        &mut self,
        typography: crate::typography::TerminalTypography,
        cx: &mut Context<Self>,
    ) {
        self.typography = typography;
        self.clear_selection();
        self.last_cols = 0;
        self.last_rows = 0;
        if let Some(bounds) = self.last_viewport {
            self.measure_viewport(bounds, cx);
        }
        cx.notify();
    }

    pub fn set_cursor_prefs(&mut self, style: CursorStyle, blink: bool, cx: &mut Context<Self>) {
        self.cursor_style = style;
        self.cursor_blink = blink;
        self.restart_blink_timer(cx);
        cx.notify();
    }

    pub fn set_copy_on_select(&mut self, enabled: bool) {
        self.copy_on_select = enabled;
    }

    fn ensure_blink_timer(&mut self, cx: &mut Context<Self>) {
        if self.blink_generation == 0 {
            self.restart_blink_timer(cx);
        }
    }

    fn restart_blink_timer(&mut self, cx: &mut Context<Self>) {
        self.blink_lit = true;
        self.blink_generation = self.blink_generation.saturating_add(1);
        let generation = self.blink_generation;
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor()
                    .timer(Duration::from_millis(CURSOR_BLINK_HALF_MS))
                    .await;
                let keep = this.update(cx, |this, cx| {
                    if this.blink_generation != generation {
                        return false;
                    }
                    this.blink_lit = !this.blink_lit;
                    if this.cursor_blink {
                        cx.notify();
                    }
                    true
                });
                match keep {
                    Ok(true) => {}
                    _ => break,
                }
            }
        })
        .detach();
    }

    pub fn cursor_paint(&self, focused: bool) -> Option<CursorPaint> {
        if !(focused && self.snapshot.cursor_visible && self.snapshot.cursor_row < self.snapshot.rows)
        {
            return None;
        }
        let cell_w = self.typography.cell_width;
        let cell_h = self.typography.cell_height;
        let (width, height, x, y) = match self.cursor_style {
            CursorStyle::Bar => (2., cell_h, 0., 0.),
            CursorStyle::Block => (cell_w, cell_h, 0., 0.),
            CursorStyle::Underline => (cell_w, 2., 0., (cell_h - 2.).max(0.)),
        };
        Some(CursorPaint {
            style: self.cursor_style,
            lit: !self.cursor_blink || self.blink_lit,
            width,
            height,
            x,
            y,
        })
    }

    pub fn clear_selection(&mut self) {
        self.selection = None;
        self.selection_anchor = None;
        self.selecting = false;
    }

    pub fn apply_snapshot(&mut self, snapshot: TerminalSnapshot) {
        if self.snapshot.line_base != snapshot.line_base || self.snapshot.lines != snapshot.lines {
            self.clear_selection();
        }
        self.snapshot = snapshot;
    }

    pub fn selected_text(&self) -> Option<String> {
        let ((c1, r1), (c2, r2)) = self.selection?;
        let text = extract_selected_text(&self.snapshot.cells, (c1, r1), (c2, r2));
        if text.is_empty() { None } else { Some(text) }
    }

    pub fn set_document_range(&mut self, range: Option<((usize, usize), (usize, usize))>) {
        self.selection = range;
    }

    pub fn set_notice(&mut self, notice: impl Into<SharedString>) {
        self.copied_notice = Some(notice.into());
    }

    pub fn copy_selection(&mut self, cx: &mut Context<Self>) -> bool {
        self.copy_selection_to_clipboard(cx, true)
    }

    pub fn copy_selection_to_clipboard(&mut self, cx: &mut Context<Self>, notice: bool) -> bool {
        let Some(text) = self.selected_text() else {
            return false;
        };
        cx.write_to_clipboard(ClipboardItem::new_string(text));
        if notice {
            self.copied_notice = Some("已复制选区".into());
        }
        cx.notify();
        true
    }

    fn send_bytes(bytes: Vec<u8>, cx: &mut Context<Self>) {
        cx.emit(TerminalInputEvent(bytes));
        cx.stop_propagation();
    }

    fn hit_cell(&self, pos: Point<Pixels>) -> Option<(usize, usize)> {
        let bounds = self.last_bounds?;
        let pad = px(theme::SP_2);
        let rel_x = pos.x - bounds.origin.x - pad;
        let rel_y = pos.y - bounds.origin.y - pad;
        if rel_x < px(0.0) || rel_y < px(0.0) {
            return None;
        }
        let row = (rel_y / px(self.typography.cell_height)).floor() as usize;
        if row >= self.snapshot.cells.len() {
            return None;
        }
        let mut acc = px(0.0);
        for (col, cell) in self.snapshot.cells[row].iter().enumerate() {
            let width = px(self.typography.cell_width * if cell.wide { 2.0 } else { 1.0 });
            if rel_x < acc + width {
                return Some((col, row));
            }
            acc += width;
        }
        self.snapshot.cells[row]
            .len()
            .checked_sub(1)
            .map(|col| (col, row))
    }
}

/// Shared renderer for immutable VT history and the live PTY suffix. Every
/// glyph/color comes from alacritty cells; no reconstructed shell prompt.
pub fn render_vt_rows(
    snapshot: &TerminalSnapshot,
    selection: Option<((usize, usize), (usize, usize))>,
) -> Div {
    let typography = crate::typography::TerminalTypography {
        family: theme::MONO_FONT.into(),
        size: theme::FONT_SIZE_TERM,
        cell_width: theme::TERM_CELL_W,
        cell_height: theme::TERM_CELL_H,
    };
    render_vt_rows_highlighted(snapshot, selection, &[], &typography)
}

/// VT 层保存的是浅色默认/ANSI 16 调色板；深色主题下映射到对应的暗色值，
/// 真彩色与自定义 RGB 保持不变。
fn map_dark_ansi(color: u32) -> u32 {
    match color {
        0x1d1d1f => 0xe8e8ed,
        0x20242a => 0x7d8590,
        0xb42318 => 0xff6b6b,
        0x176b38 => 0x7ee787,
        0x915c00 => 0xffd580,
        0x0059c4 => 0x6cb6ff,
        0x892c9b => 0xd2a8ff,
        0x00697a => 0x56d4dd,
        0x686d76 => 0xc9d1d9,
        0x57606a => 0x8b949e,
        0xd03228 => 0xff7b72,
        0x1b7c42 => 0x7ee787,
        0xa36900 => 0xffd580,
        0x166bd5 => 0x79c0ff,
        0x9c3fb1 => 0xd2a8ff,
        0x007c91 => 0x56d4dd,
        0x838991 => 0xf0f6fc,
        other => other,
    }
}

/// 返回 (前景, 背景)。默认背景返回 None，让画布底色/亚克力透出，
/// 避免每个默认单元格重复铺 alpha 把玻璃层叠成不透明。
fn resolve_terminal_colors(fg_raw: u32, bg_raw: u32) -> (Rgba, Option<Rgba>) {
    let palette = theme::palette();
    let fg = if fg_raw == 0x1d1d1f {
        palette.term_fg
    } else if palette.is_dark {
        rgb(map_dark_ansi(fg_raw))
    } else {
        rgb(fg_raw)
    };
    let bg = if bg_raw == 0xffffff {
        None
    } else if palette.is_dark {
        Some(rgb(map_dark_ansi(bg_raw)))
    } else {
        Some(rgb(bg_raw))
    };
    (fg, bg)
}

pub fn render_vt_rows_highlighted(
    snapshot: &TerminalSnapshot,
    selection: Option<((usize, usize), (usize, usize))>,
    search: &[(usize, usize)],
    typography: &crate::typography::TerminalTypography,
) -> Div {
    let mut lines = div()
        .flex()
        .flex_col()
        .w_full()
        .flex_shrink_0()
        .overflow_hidden();
    for (idx, row) in snapshot.cells.iter().enumerate() {
        let mut line = div()
            .h(px(typography.cell_height))
            .flex_shrink_0()
            .flex()
            .flex_row()
            .flex_nowrap()
            .overflow_hidden();
        let mut run = String::new();
        let mut run_fg = theme::term_fg();
        let mut run_bg: Option<Rgba> = None;
        let mut run_style = 0u8;
        let flush = |line: Div,
                     run: &mut String,
                     fg: Rgba,
                     bg: Option<Rgba>,
                     width: f32,
                     style: u8| {
            if run.is_empty() {
                return line;
            }
            let text = std::mem::take(run);
            line.child(
                div()
                    .h(px(typography.cell_height))
                    .flex_shrink_0()
                    .when(width > 0.0, |d| d.w(px(width)).flex_shrink_0())
                    .when(bg.is_some(), |d| d.bg(bg.unwrap()))
                    .text_color(fg)
                    .when(style & 1 != 0, |d| d.font_weight(FontWeight::BOLD))
                    .when(style & 2 != 0, |d| d.italic())
                    .when(style & 4 != 0, |d| d.underline())
                    .when(style & 8 != 0, |d| d.line_through())
                    .whitespace_nowrap()
                    .child(text),
            )
        };
        let mut current_width = 0.0_f32;
        for (col, cell) in row.iter().enumerate() {
            let selected = selection.is_some_and(|((c1, r1), (c2, r2))| {
                let (start, end) = if (r1, c1) <= (r2, c2) {
                    ((r1, c1), (r2, c2))
                } else {
                    ((r2, c2), (r1, c1))
                };
                (idx, col) >= start && (idx, col) <= end
            });
            let (mut fg, mut bg) = resolve_terminal_colors(cell.fg.to_u32(), cell.bg.to_u32());
            if selected {
                fg = theme::term_fg();
                bg = Some(theme::term_selection_bg());
            } else if search.iter().any(|cell| *cell == (idx, col)) {
                fg = theme::term_fg();
                bg = Some(theme::term_search_bg());
            }
            let w = typography.cell_width * if cell.wide { 2.0 } else { 1.0 };
            let same = !cell.wide
                && !run.is_empty()
                && fg == run_fg
                && bg == run_bg
                && cell.styles == run_style;
            if same {
                cell.append_text(&mut run);
                current_width += w;
            } else {
                line = flush(line, &mut run, run_fg, run_bg, current_width, run_style);
                cell.append_text(&mut run);
                run_fg = fg;
                run_bg = bg;
                run_style = cell.styles;
                current_width = w;
            }
            // A CJK fallback glyph need not have exactly 2× the Latin advance.
            // Give every wide cell its actual two-column box, so following
            // characters, hit testing and the cursor cannot drift apart.
            if cell.wide {
                line = flush(line, &mut run, run_fg, run_bg, current_width, run_style);
                current_width = 0.;
            }
        }
        line = flush(line, &mut run, run_fg, run_bg, current_width, run_style);
        lines = lines.child(line);
    }

    lines
        .font_family(typography.family.clone())
        .text_size(px(typography.size))
        .line_height(px(typography.cell_height))
        .text_color(theme::term_fg())
}

impl Render for TerminalView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let paint = self.cursor_paint(self.focus.is_focused(window));
        self.last_cursor_paint = paint.clone();
        let view = cx.entity().downgrade();
        let lines = render_vt_rows_highlighted(
            &self.snapshot,
            self.selection,
            &self.search_cells,
            &self.typography,
        );

        div()
            .id("mvp-terminal")
            .track_focus(&self.focus)
            .key_context("MvpTerminal")
            .tab_index(0)
            .flex()
            .flex_col()
            .w_full()
            .when(self.full_screen, |d| d.h_full().min_h_0())
            .when(!self.full_screen, |d| {
                d.h(px(self.snapshot.rows.max(1) as f32
                    * self.typography.cell_height
                    + 2.0 * theme::SP_2))
                    .flex_shrink_0()
            })
            .relative()
            .p(px(theme::SP_2))
            .font_family(self.typography.family.clone())
            .text_size(px(self.typography.size))
            .bg(theme::term_surface_inner())
            .text_color(theme::term_fg())
            .overflow_hidden()
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, event: &MouseDownEvent, window, cx| {
                    this.focus.focus(window, cx);
                    if this.document_selection.is_some() {
                        return;
                    }
                    if let Some(cell) = this.hit_cell(event.position) {
                        this.selecting = true;
                        this.selection_anchor = Some(cell);
                        this.selection = None;
                    } else {
                        this.selecting = false;
                        this.selection = None;
                    }
                    this.copied_notice = None;
                    cx.notify();
                }),
            )
            .on_mouse_move(cx.listener(|this, event: &MouseMoveEvent, _window, cx| {
                if this.document_selection.is_some() {
                    return;
                }
                if this.selecting {
                    if let Some(cell) = this.hit_cell(event.position) {
                        if let Some(start) = this.selection_anchor {
                            if start != cell {
                                this.selection = Some((start, cell));
                            }
                            cx.notify();
                        }
                    }
                }
            }))
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|this, event: &MouseUpEvent, _window, cx| {
                    if this.document_selection.is_some() {
                        this.selecting = false;
                        return;
                    }
                    if this.selecting {
                        if let Some(cell) = this.hit_cell(event.position) {
                            if let Some((start, _)) = this.selection {
                                this.selection = Some((start, cell));
                            }
                        }
                        this.selecting = false;
                        if this.copy_on_select {
                            let _ = this.copy_selection_to_clipboard(cx, false);
                        }
                        cx.notify();
                    }
                }),
            )
            .on_scroll(cx.listener(|this, event: &ScrollEvent, _window, cx| {
                let lines = match event.delta {
                    ScrollDelta::Lines(pt) => pt.y.round() as i32,
                    ScrollDelta::Pixels(pt) => {
                        let n = (pt.y / px(this.typography.cell_height)).round();
                        n as i32
                    }
                };
                if lines != 0 && this.full_screen {
                    cx.emit(TerminalScrollEvent {
                        delta: lines,
                        to_bottom: false,
                    });
                    cx.stop_propagation();
                }
            }))
            .on_key_down(cx.listener(|this, event: &KeyDownEvent, _window, cx| {
                let ks = &event.keystroke;
                // Copy uses Ctrl+Shift+C so Ctrl+C still goes to the PTY (SIGINT).
                if ks.modifiers.control
                    && ks.modifiers.shift
                    && (ks.key.eq_ignore_ascii_case("c")
                        || ks.key_char.as_deref() == Some("C")
                        || ks.key_char.as_deref() == Some("c"))
                {
                    cx.emit(TerminalCopyEvent);
                    cx.stop_propagation();
                    return;
                }
                this.clear_selection();
                this.copied_notice = None;
                this.blink_lit = true;
                // Official 直通: Ctrl+V pastes; default shortcut is also
                // Ctrl+Shift+V. Shift+Insert is the Linux paste key. Do not
                // fall through to encode_keystroke (^V or U+2060).
                if is_terminal_paste_key(
                    ks.key.as_str(),
                    ks.key_char.as_deref(),
                    ks.modifiers.control,
                    ks.modifiers.alt,
                    ks.modifiers.shift,
                ) {
                    let text = cx
                        .read_from_clipboard()
                        .and_then(|item| item.text())
                        .map(|s| s.to_string())
                        .unwrap_or_default();
                    cx.emit(TerminalPasteEvent(text));
                    cx.stop_propagation();
                    return;
                }
                if let Some(bytes) = encode_keystroke(KeyInput {
                    key: ks.key.as_str(),
                    key_char: ks.key_char.as_deref(),
                    control: ks.modifiers.control,
                    alt: ks.modifiers.alt,
                    shift: ks.modifiers.shift,
                }) {
                    Self::send_bytes(bytes, cx);
                }
            }))
            .child(lines)
            .when(paint.as_ref().is_some_and(|p| p.lit), |d| {
                let p = paint.as_ref().unwrap();
                d.child(
                    div()
                        .absolute()
                        .left(px(theme::SP_2
                            + self.snapshot.cursor_col as f32
                                * self.typography.cell_width
                            + p.x))
                        .top(px(theme::SP_2
                            + self.snapshot.cursor_row as f32
                                * self.typography.cell_height
                            + p.y))
                        .w(px(p.width))
                        .h(px(p.height))
                        .bg(theme::term_fg()),
                )
            })
            .child(
                canvas(
                    move |bounds, _window, app| {
                        let _ = view.update(app, |this, _cx| {
                            this.last_bounds = Some(bounds);
                            if let Some(selection) = &this.document_selection {
                                let mut content = bounds;
                                content.origin.x += px(theme::SP_2);
                                content.origin.y += px(theme::SP_2);
                                content.size.width -= px(2. * theme::SP_2);
                                content.size.height -= px(2. * theme::SP_2);
                                selection.borrow_mut().register(
                                    crate::selection::LIVE_BLOCK,
                                    crate::selection::Geometry {
                                        bounds: content,
                                        snapshot: this.snapshot.clone(),
                                        cell_width: this.typography.cell_width,
                                        cell_height: this.typography.cell_height,
                                    },
                                );
                            }
                        });
                    },
                    |_bounds, _state, _window, _cx| {},
                )
                .absolute()
                .inset_0()
                .size_full(),
            )
            .when_some(self.copied_notice.clone(), |d, notice| {
                d.child(
                    div()
                        .absolute()
                        .top(px(theme::SP_1))
                        .right(px(theme::SP_2))
                        .text_size(px(theme::FONT_SIZE_XS))
                        .text_color(theme::muted())
                        .child(notice),
                )
            })
            .when_some(self.error.clone(), |d, err| {
                d.child(div().mt_1().text_color(theme::danger()).child(err))
            })
    }
}

#[derive(Clone, Debug)]
pub struct TerminalInputEvent(pub Vec<u8>);

#[derive(Clone, Debug)]
pub struct TerminalResizeEvent {
    pub cols: usize,
    pub rows: usize,
}

#[derive(Clone, Debug)]
pub struct TerminalScrollEvent {
    pub delta: i32,
    pub to_bottom: bool,
}

#[derive(Clone, Debug)]
pub struct TerminalPasteEvent(pub String);

impl EventEmitter<TerminalInputEvent> for TerminalView {}
impl EventEmitter<TerminalResizeEvent> for TerminalView {}
impl EventEmitter<TerminalScrollEvent> for TerminalView {}
impl EventEmitter<TerminalPasteEvent> for TerminalView {}

impl Focusable for TerminalView {
    fn focus_handle(&self, _cx: &App) -> FocusHandle {
        self.focus.clone()
    }
}

pub struct TerminalCopyEvent;
impl EventEmitter<TerminalCopyEvent> for TerminalView {}
