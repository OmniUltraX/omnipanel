//! Reading-order selection over real PTY cells and GPUI-shaped semantic text.
//! Semantic labels are never passed through a VT or replaced by a page-copy button.
use omnipanel_ui::tokens as theme;
use gpui_kit::{Bounds, Pixels, Point, px};
use omnipanel_app_core::TerminalSnapshot;
use std::collections::BTreeMap;
pub const LIVE_BLOCK: usize = usize::MAX;
/// One production/test scheduler. The owner keeps the captured-tab, busy/TUI
/// and pressed-selection guards; cancelling its Task stops subsequent ticks.
/// Tests drive real pointer input + this clock, never set scroll offsets.
pub fn spawn_drag_timer<T: 'static>(
    cx: &mut gpui_kit::Context<T>,
    mut tick: impl FnMut(&mut T, &mut gpui_kit::Context<T>) -> bool + 'static,
) -> gpui_kit::Task<()> {
    cx.spawn(async move |owner, cx| {
        loop {
            cx.background_executor()
                .timer(std::time::Duration::from_millis(30))
                .await;
            if !owner.update(cx, |this, cx| tick(this, cx)).unwrap_or(false) {
                break;
            }
        }
    })
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
struct CellPoint {
    block: usize,
    row: usize,
    col: usize,
}
pub struct Geometry {
    pub bounds: Bounds<Pixels>,
    pub snapshot: TerminalSnapshot,
    pub cell_width: f32,
    pub cell_height: f32,
}
#[derive(Default)]
pub struct DocumentSelection {
    pub geometry: BTreeMap<usize, Geometry>,
    pub rich: BTreeMap<usize, gpui_kit::TextLayout>,
    pub viewport: Option<Bounds<Pixels>>,
    pub pointer: Option<Point<Pixels>>,
    anchor: Option<CellPoint>,
    end: Option<CellPoint>,
    pub dragging: bool,
}
impl DocumentSelection {
    pub fn clear(&mut self) {
        self.anchor = None;
        self.end = None;
        self.dragging = false;
    }

    /// Finalize a live-block selection over the first occurrence of `needle`.
    /// Used by the isolated acceptance driver (and tests) to exercise the same
    /// copy-on-select path as a pointer MouseUp, without changing manual UI.
    pub fn select_needle(&mut self, needle: &str) -> bool {
        if needle.is_empty() {
            return false;
        }
        let Some(g) = self.geometry.get(&LIVE_BLOCK) else {
            return false;
        };
        let mut found = None;
        for (row, cells) in g.snapshot.cells.iter().enumerate() {
            let chars: String = cells.iter().map(|c| c.ch).collect();
            if let Some(col) = chars.find(needle) {
                let last = col + needle.chars().count().saturating_sub(1);
                found = Some((row, col, last));
                break;
            }
        }
        let Some((row, col, last)) = found else {
            return false;
        };
        if last < col {
            return false;
        }
        self.anchor = Some(CellPoint {
            block: LIVE_BLOCK,
            row,
            col,
        });
        self.end = Some(CellPoint {
            block: LIVE_BLOCK,
            row,
            col: last,
        });
        self.dragging = false;
        true
    }
    pub fn register(&mut self, index: usize, geometry: Geometry) {
        if self
            .geometry
            .get(&index)
            .is_some_and(|old| old.snapshot.cells != geometry.snapshot.cells)
        {
            self.clear();
        }
        self.geometry.insert(index, geometry);
    }
    pub fn begin_frame(&mut self) {
        // Semantic labels are rebuilt by the document owner. Keep PTY leaf
        // geometry: GPUI may reuse the live Entity's cached render subtree.
        // Session/document reset already clears its PTY map explicitly.
        self.rich.clear();
    }
    pub fn register_text(&mut self, key: usize, layout: gpui_kit::TextLayout) {
        self.rich.insert(key, layout);
    }
    pub fn text_range(&self, key: usize, text: &str) -> Option<std::ops::Range<usize>> {
        let (a, b) = self.ordered()?;
        if key < a.block || key > b.block {
            return None;
        }
        let start = if key == a.block {
            a.col.min(text.len())
        } else {
            0
        };
        let mut end = if key == b.block {
            b.col.min(text.len())
        } else {
            text.len()
        };
        if !text.is_char_boundary(start) || !text.is_char_boundary(end) {
            return None;
        }
        if end < text.len() {
            end += text[end..].chars().next()?.len_utf8();
        }
        (start < end && text.is_char_boundary(start) && text.is_char_boundary(end))
            .then_some(start..end)
    }
    /// A bounded velocity; timer calls this without requiring further mouse moves.
    pub fn auto_scroll_delta(&self) -> f32 {
        if !self.dragging {
            return 0.;
        }
        let (Some(p), Some(v)) = (self.pointer, self.viewport) else {
            return 0.;
        };
        let y = (p.y - v.top()) / px(1.);
        let h = v.size.height / px(1.);
        if y < 24. {
            ((24. - y) * 0.65).clamp(2., 24.)
        } else if y > h - 24. {
            -((y - h + 24.) * 0.65).clamp(2., 24.)
        } else {
            0.
        }
    }
    pub fn edge_tick(&mut self, scroll: &gpui_kit::ScrollHandle) -> bool {
        let delta = self.auto_scroll_delta();
        if delta == 0. {
            return false;
        }
        let old = scroll.offset();
        let y = (old.y + px(delta)).clamp(-scroll.max_offset().y, px(0.));
        scroll.set_offset(gpui_kit::point(old.x, y));
        if let Some(p) = self.pointer {
            self.extend(p);
        }
        y != old.y
    }
    fn hit(&self, point: Point<Pixels>, nearest: bool) -> Option<CellPoint> {
        let pty = (|| {
            let (&block, g) = self
                .geometry
                .iter()
                .filter(|(_, g)| !g.snapshot.cells.is_empty())
                .filter(|(_, g)| {
                    nearest || (point.y >= g.bounds.top() && point.y < g.bounds.bottom())
                })
                .min_by(|(_, a), (_, b)| {
                    let distance = |g: &Geometry| {
                        if point.y < g.bounds.top() {
                            g.bounds.top() - point.y
                        } else if point.y > g.bounds.bottom() {
                            point.y - g.bounds.bottom()
                        } else {
                            px(0.)
                        }
                    };
                    distance(a)
                        .partial_cmp(&distance(b))
                        .unwrap_or(std::cmp::Ordering::Equal)
                })?;
            let row = (((point.y - g.bounds.top()) / px(g.cell_height))
                .floor()
                .max(0.) as usize)
                .min(g.snapshot.cells.len() - 1);
            let cells = &g.snapshot.cells[row];
            let x = point.x - g.bounds.left();
            let mut width = px(0.);
            let mut col = cells.len().saturating_sub(1);
            for (i, cell) in cells.iter().enumerate() {
                width += px(g.cell_width * if cell.wide { 2. } else { 1. });
                if x < width {
                    col = i;
                    break;
                }
            }
            Some(CellPoint { block, row, col })
        })();
        let rich = self
            .rich
            .iter()
            .filter(|(_, l)| nearest || l.bounds().contains(&point))
            .min_by(|(_, a), (_, b)| {
                distance(a.bounds(), point).total_cmp(&distance(b.bounds(), point))
            })
            .map(|(&block, l)| CellPoint {
                block,
                row: 0,
                col: l.index_for_position(point).unwrap_or_else(|i| i),
            });
        match (pty, rich) {
            (Some(a), Some(b)) => {
                let da = distance(self.geometry[&a.block].bounds, point);
                let db = distance(self.rich[&b.block].bounds(), point);
                Some(if db <= da { b } else { a })
            }
            (a, b) => a.or(b),
        }
    }
    pub fn begin(&mut self, point: Point<Pixels>) -> bool {
        self.clear();
        self.pointer = Some(point);
        self.anchor = self.hit(point, false);
        self.dragging = self.anchor.is_some();
        self.dragging
    }
    pub fn extend(&mut self, point: Point<Pixels>) -> bool {
        if !self.dragging {
            return false;
        }
        self.pointer = Some(point);
        self.end = self.hit(point, true);
        true
    }
    fn ordered(&self) -> Option<(CellPoint, CellPoint)> {
        let (a, b) = (self.anchor?, self.end?);
        if a == b {
            return None;
        }
        Some(if a <= b { (a, b) } else { (b, a) })
    }
    pub fn range(&self, index: usize) -> Option<((usize, usize), (usize, usize))> {
        let (a, b) = self.ordered()?;
        if index < a.block || index > b.block {
            return None;
        }
        Some((
            if index == a.block {
                (a.col, a.row)
            } else {
                (0, 0)
            },
            if index == b.block {
                (b.col, b.row)
            } else {
                (usize::MAX, usize::MAX)
            },
        ))
    }
    pub fn text(&self) -> Option<String> {
        let (a, b) = self.ordered()?;
        let mut out = String::new();
        let mut keys: Vec<_> = self
            .geometry
            .keys()
            .chain(self.rich.keys())
            .copied()
            .collect();
        keys.sort_unstable();
        keys.dedup();
        for index in keys {
            if let Some(layout) = self.rich.get(&index) {
                let text = layout.text();
                if let Some(range) = self.text_range(index, &text) {
                    if !out.is_empty() && !out.ends_with('\n') {
                        out.push('\n');
                    }
                    out.push_str(&text[range]);
                    if index < b.block && !out.ends_with('\n') {
                        out.push('\n');
                    }
                }
                continue;
            }
            let g = &self.geometry[&index];
            if index < a.block || index > b.block {
                continue;
            }
            for (row, cells) in g.snapshot.cells.iter().enumerate() {
                if (index, row) < (a.block, a.row) || (index, row) > (b.block, b.row) {
                    continue;
                }
                let start = if (index, row) == (a.block, a.row) {
                    a.col
                } else {
                    0
                };
                let end = if (index, row) == (b.block, b.row) {
                    b.col.saturating_add(1)
                } else {
                    cells.len()
                };
                let line: String = cells
                    .iter()
                    .skip(start)
                    .take(end.saturating_sub(start))
                    .fold(String::new(), |mut text, cell| {
                        cell.append_text(&mut text);
                        text
                    });
                out.push_str(line.trim_end());
                if (index, row) < (b.block, b.row)
                    && !g.snapshot.wrapped.get(row).copied().unwrap_or(false)
                {
                    out.push('\n');
                }
            }
        }
        if out.is_empty() { None } else { Some(out) }
    }
}
fn distance(bounds: Bounds<Pixels>, point: Point<Pixels>) -> f32 {
    let dy = if point.y < bounds.top() {
        bounds.top() - point.y
    } else if point.y > bounds.bottom() {
        point.y - bounds.bottom()
    } else {
        px(0.)
    };
    let dx = if point.x < bounds.left() {
        bounds.left() - point.x
    } else if point.x > bounds.right() {
        point.x - bounds.right()
    } else {
        px(0.)
    };
    dy / px(1.) * 1000. + dx / px(1.)
}
/// Stable slots reserve reading-order positions for each actual document block.
pub fn block_key(block: usize) -> usize {
    block * 64
}
#[derive(Clone)]
pub struct SelectionScope {
    pub selection: std::rc::Rc<std::cell::RefCell<DocumentSelection>>,
    pub key: usize,
}
impl SelectionScope {
    pub fn label(
        &self,
        segment: usize,
        text: impl Into<gpui_kit::SharedString>,
    ) -> gpui_kit::AnyElement {
        use gpui_kit::*;
        let text = text.into();
        let key = self.key + segment;
        let highlights = self.selection.borrow().text_range(key, &text).map(|r| {
            (
                r,
                HighlightStyle {
                    background_color: Some(theme::accent_active_soft().into()),
                    ..Default::default()
                },
            )
        });
        let text = StyledText::new(text).with_highlights(highlights);
        let layout = text.layout().clone();
        let selection = self.selection.clone();
        div()
            .relative()
            .child(text)
            .child(
                canvas(
                    move |_, _, _| {
                        selection.borrow_mut().register_text(key, layout);
                    },
                    |_, _, _, _| {},
                )
                .absolute()
                .inset_0()
                .size_full(),
            )
            .into_any_element()
    }
}
pub fn label(
    scope: Option<&SelectionScope>,
    segment: usize,
    text: impl Into<gpui_kit::SharedString>,
) -> gpui_kit::AnyElement {
    use gpui_kit::*;
    let text = text.into();
    match scope {
        Some(s) => s.label(segment, text),
        None => div().child(text).into_any_element(),
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use gpui_kit::{point, size};
    use omnipanel_app_core::VtTerminal;
    #[test]
    fn selection_crosses_real_blocks_in_both_directions_without_copying_cards() {
        let mut a = VtTerminal::new(20, 6);
        a.advance("one中文".as_bytes());
        let mut b = VtTerminal::new(20, 6);
        b.advance(b"two");
        let mut s = DocumentSelection::default();
        s.register(
            0,
            Geometry {
                cell_width: theme::TERM_CELL_W,
                cell_height: theme::TERM_CELL_H,
                bounds: Bounds::new(point(px(0.), px(0.)), size(px(200.), px(17.))),
                snapshot: a.snapshot(),
            },
        );
        s.register(
            LIVE_BLOCK,
            Geometry {
                cell_width: theme::TERM_CELL_W,
                cell_height: theme::TERM_CELL_H,
                bounds: Bounds::new(point(px(0.), px(100.)), size(px(200.), px(17.))),
                snapshot: b.snapshot(),
            },
        );
        s.anchor = Some(CellPoint {
            block: 0,
            row: 0,
            col: 0,
        });
        s.end = Some(CellPoint {
            block: LIVE_BLOCK,
            row: 0,
            col: 2,
        });
        let copy = s.text().unwrap();
        assert!(copy.starts_with("one中文\n"));
        assert!(copy.ends_with("two"));
        std::mem::swap(&mut s.anchor, &mut s.end);
        assert_eq!(s.text().unwrap(), copy);
        s.register(
            0,
            Geometry {
                cell_width: theme::TERM_CELL_W,
                cell_height: theme::TERM_CELL_H,
                bounds: Bounds::new(point(px(0.), px(0.)), size(px(200.), px(17.))),
                snapshot: b.snapshot(),
            },
        );
        assert!(
            s.text().is_none(),
            "changed live cells must invalidate selection"
        );
    }
}

#[cfg(test)]
mod rich_render_tests {
    use super::*;
    use gpui_kit as gpui;
    use gpui_kit::{
        Context, DispatchPhase, FocusHandle, Focusable, InteractiveElement, IntoElement, Modifiers,
        MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, ParentElement, Render,
        ScrollHandle, StatefulInteractiveElement, Styled, Task, TestAppContext, Window, canvas,
        div, point,
    };
    use std::{cell::RefCell, rc::Rc, time::Duration};
    struct Harness {
        selection: Rc<RefCell<DocumentSelection>>,
        scroll: ScrollHandle,
        task: Option<Task<()>>,
        other_selection: Rc<RefCell<DocumentSelection>>,
        other_scroll: ScrollHandle,
        active_tab: u8,
        ticks: Vec<(u8, Pixels)>,
        focus: FocusHandle,
    }
    impl Harness {
        fn active_selection(&self) -> Rc<RefCell<DocumentSelection>> {
            if self.active_tab == 1 {
                self.selection.clone()
            } else {
                self.other_selection.clone()
            }
        }
        fn active_scroll(&self) -> ScrollHandle {
            if self.active_tab == 1 {
                self.scroll.clone()
            } else {
                self.other_scroll.clone()
            }
        }
        fn switch_tab(&mut self) {
            self.active_tab = 2;
            // Same cancellation semantics as NativeApp::apply_tab_selection:
            // drop task + stop every session's in-progress drag, retain text.
            self.task = None;
            self.selection.borrow_mut().dragging = false;
            self.other_selection.borrow_mut().dragging = false;
        }
    }
    impl Focusable for Harness {
        fn focus_handle(&self, _: &gpui::App) -> FocusHandle {
            self.focus.clone()
        }
    }
    impl Render for Harness {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            self.active_selection().borrow_mut().begin_frame();
            let scope = SelectionScope {
                selection: self.active_selection(),
                key: 64,
            };
            let capture = self.active_selection();
            let viewport_scroll = self.active_scroll();
            let owner = cx.entity().downgrade();
            let mut vt = omnipanel_app_core::VtTerminal::new(50, 2);
            vt.advance(b"\x1b[1;3;4;9mPTY-FIRST\x1b[0m");
            let mut snapshot = vt.snapshot();
            snapshot.cells.truncate(1);
            snapshot.lines.truncate(1);
            snapshot.rows = 1;
            let geometry = self.active_selection();
            let selected = self.active_selection().borrow().range(0);
            let pty = div()
                .relative()
                .child(crate::view::render_vt_rows(&snapshot, selected))
                .child(
                    canvas(
                        move |bounds, _, _| {
                            geometry.borrow_mut().register(
                                0,
                                Geometry {
                                    bounds,
                                    snapshot,
                                    cell_width: theme::TERM_CELL_W,
                                    cell_height: theme::TERM_CELL_H,
                                },
                            )
                        },
                        |_, _, _, _| {},
                    )
                    .absolute()
                    .inset_0()
                    .size_full(),
                );
            div()
                .id("rich-selection-viewport")
                .relative()
                .w(px(400.))
                .h(px(180.))
                .overflow_y_scroll()
                .track_scroll(&self.active_scroll())
                .track_focus(&self.focus)
                // Test-only tab shortcut lets the real GPUI keyboard event
                // switch session while LEFT REMAINS PRESSED at the edge.
                .on_key_down(cx.listener(|h, e: &gpui::KeyDownEvent, _, cx| {
                    if e.keystroke.key == "f6" {
                        h.switch_tab();
                        cx.notify();
                    }
                }))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .w_full()
                        .flex_shrink_0()
                        .line_height(px(17.))
                        .child(pty)
                        .child(scope.label(0, "思考完成"))
                        .child(scope.label(1, "VISIBLE-THINKING 中文"))
                        .child(scope.label(2, "echo PUBLIC-COMMAND"))
                        .child(
                            div()
                                .id("not-semantic-button")
                                .h(px(22.))
                                .child("DO-NOT-COPY-BUTTON"),
                        )
                        .child(scope.label(3, "命令已完成 · 退出码 0"))
                        .child(scope.label(4, "RESULT-END"))
                        .child(div().h(px(900.)).flex_shrink_0()),
                )
                .child(
                    canvas(
                        move |_, _, _| {
                            capture.borrow_mut().viewport = Some(viewport_scroll.bounds())
                        },
                        move |_, _, w, _| {
                            let move_owner = owner.clone();
                            w.on_mouse_event(move |e: &MouseMoveEvent, phase, _, cx| {
                                if phase == DispatchPhase::Capture {
                                    let _ = move_owner.update(cx, |h, cx| {
                                        if h.active_selection().borrow_mut().extend(e.position) {
                                            cx.notify();
                                        }
                                    });
                                }
                            });
                            let up_owner = owner.clone();
                            w.on_mouse_event(move |_: &MouseUpEvent, phase, _, cx| {
                                if phase == DispatchPhase::Capture {
                                    let _ = up_owner.update(cx, |h, _| {
                                        h.active_selection().borrow_mut().dragging = false;
                                        h.task = None;
                                    });
                                }
                            });
                        },
                    )
                    .absolute()
                    .inset_0()
                    .size_full(),
                )
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|h, e: &MouseDownEvent, _, cx| {
                        if h.active_selection().borrow_mut().begin(e.position) {
                            let id = h.active_tab;
                            h.task = Some(spawn_drag_timer(cx, move |h, cx| {
                                if h.active_tab != id {
                                    return false;
                                }
                                let selection = h.active_selection();
                                let mut selection = selection.borrow_mut();
                                if !selection.dragging {
                                    return false;
                                }
                                let scroll = h.active_scroll();
                                if selection.edge_tick(&scroll) {
                                    cx.notify();
                                }
                                h.ticks.push((id, scroll.offset().y));
                                true
                            }));
                            cx.notify();
                        }
                    }),
                )
        }
    }
    #[gpui::test]
    fn real_shaped_text_and_pty_selection_copy_order_and_timer_scroll(cx: &mut TestAppContext) {
        cx.update(gpui::init);
        let selection = Rc::new(RefCell::new(DocumentSelection::default()));
        let saved = selection.clone();
        let (view, cx) = cx.add_window_view(move |window, cx| {
            let focus = cx.focus_handle();
            focus.focus(window, cx);
            Harness {
                selection,
                scroll: ScrollHandle::new(),
                task: None,
                other_selection: Rc::new(RefCell::new(DocumentSelection::default())),
                other_scroll: ScrollHandle::new(),
                active_tab: 1,
                ticks: Vec::new(),
                focus,
            }
        });
        cx.update(|w, cx| w.draw(cx).clear(cx));
        assert_eq!(
            saved.borrow().rich.len(),
            5,
            "real semantic TextLayouts painted"
        );
        let a = saved.borrow().geometry[&0].bounds.origin + point(px(1.), px(8.));
        let b = saved.borrow().rich[&68].position_for_index(9).unwrap() + point(px(1.), px(6.));
        cx.simulate_mouse_down(a, MouseButton::Left, Modifiers::default());
        cx.simulate_mouse_move(b, MouseButton::Left, Modifiers::default());
        cx.update(|w, cx| w.draw(cx).clear(cx));
        cx.simulate_mouse_up(b, MouseButton::Left, Modifiers::default());
        let text = saved.borrow().text().unwrap();
        assert!(text.starts_with("PTY-FIRST\n思考完成\nVISIBLE-THINKING 中文\necho PUBLIC-COMMAND\n命令已完成 · 退出码 0\nRESULT-END"),"actual selected reading order: {text:?}");
        assert!(!text.contains("DO-NOT-COPY"));
        cx.simulate_mouse_down(b, MouseButton::Left, Modifiers::default());
        cx.simulate_mouse_move(a, MouseButton::Left, Modifiers::default());
        cx.simulate_mouse_up(a, MouseButton::Left, Modifiers::default());
        assert_eq!(
            saved.borrow().text().unwrap(),
            text,
            "reverse selection copies the same real text"
        );
        cx.simulate_mouse_down(a, MouseButton::Left, Modifiers::default());
        let edge = point(px(25.), px(178.));
        cx.simulate_mouse_move(edge, MouseButton::Left, Modifiers::default());
        cx.run_until_parked();
        let before = view.read_with(cx, |h, _| h.scroll.offset().y);
        let fixed_viewport = saved.borrow().viewport.unwrap();
        let mut previous = before;
        let mut offsets = Vec::new();
        for tick in 1..=6 {
            cx.executor().advance_clock(Duration::from_millis(31));
            cx.run_until_parked();
            cx.update(|w, cx| w.draw(cx).clear(cx));
            assert_eq!(
                saved.borrow().viewport.unwrap(),
                fixed_viewport,
                "viewport must stay fixed while content scrolls"
            );
            let current = view.read_with(cx, |h, _| h.scroll.offset().y);
            assert!(
                current < previous,
                "tick {tick}: held STATIONARY edge must continue without any extra move: {previous:?}->{current:?}"
            );
            assert!(saved.borrow().dragging);
            offsets.push(current);
            previous = current;
        }
        let after = previous;
        let ticks = view.read_with(cx, |h, _| h.ticks.len());
        assert_eq!(ticks, 6);
        cx.simulate_mouse_up(edge, MouseButton::Left, Modifiers::default());
        assert!(!saved.borrow().dragging);
        assert!(view.read_with(cx, |h, _| h.task.is_none()));
        cx.executor().advance_clock(Duration::from_millis(300));
        cx.run_until_parked();
        assert_eq!(view.read_with(cx, |h, _| h.scroll.offset().y), after);
        assert_eq!(
            view.read_with(cx, |h, _| h.ticks.len()),
            ticks,
            "mouseup cancels the timer itself, not only scroll motion"
        );
        eprintln!(
            "[held-edge-input] real_mouse_down_move=true additional_moves=0 ticks_30ms={offsets:?} mouseup_task_none=true post_up_ticks=0"
        );

        // Select a still-visible real shaped result row after the first drag;
        // resume held-edge input, then switch tab via an actual key event
        // WITHOUT mouse-up. Old/new scroll offsets and timer must freeze.
        let b2 = saved.borrow().rich[&68].position_for_index(3).unwrap() + point(px(1.), px(6.));
        assert!(saved.borrow().viewport.unwrap().contains(&b2));
        cx.simulate_mouse_down(b2, MouseButton::Left, Modifiers::default());
        cx.simulate_mouse_move(edge, MouseButton::Left, Modifiers::default());
        cx.run_until_parked();
        for _ in 0..2 {
            cx.executor().advance_clock(Duration::from_millis(31));
            cx.run_until_parked();
            cx.update(|w, cx| w.draw(cx).clear(cx));
        }
        assert!(saved.borrow().dragging);
        let old = view.read_with(cx, |h, _| h.scroll.offset().y);
        assert!(old < after);
        cx.simulate_keystrokes("f6");
        cx.update(|w, cx| w.draw(cx).clear(cx));
        let switched_ticks = view.read_with(cx, |h, _| {
            assert_eq!(h.active_tab, 2);
            assert!(h.task.is_none());
            assert!(!h.selection.borrow().dragging && !h.other_selection.borrow().dragging);
            h.ticks.len()
        });
        cx.executor().advance_clock(Duration::from_millis(300));
        cx.run_until_parked();
        view.read_with(cx, |h, _| {
            assert_eq!(
                h.scroll.offset().y,
                old,
                "inactive tab must not continue scrolling"
            );
            assert_eq!(
                h.other_scroll.offset().y,
                px(0.),
                "new tab must not inherit old drag"
            );
            assert_eq!(h.ticks.len(), switched_ticks, "tab switch cancels timer");
        });
        cx.simulate_mouse_up(edge, MouseButton::Left, Modifiers::default());
        eprintln!(
            "[held-edge-tab-input] actual_f6_while_left_pressed=true old_offset={old:?} new_offset=0 post_switch_ticks=0"
        );
    }
}
