//! Application-owned titlebar. Native APIs, never synthetic shell/WM commands.
use crate::theme;
use gpui_kit::component::button::{Button, ButtonCustomVariant, ButtonVariants};
use gpui_kit::component::{InteractiveElementExt, Sizable, Size};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::{
    AnyElement, App, Context, Div, InteractiveElement, IntoElement, MouseButton, ParentElement,
    Pixels, Point, Render, Stateful, StatefulInteractiveElement, Styled, Window, WindowControlArea,
    div, px, rgba,
};
use std::rc::Rc;
pub const HEIGHT: f32 = 30.;
pub const WINDOW_TITLE: &str = "OmniPanel Native";

// Our WindowOptions always request a transparent, application-owned titlebar.
// GPUI Windows uses that to suppress the OS caption in WM_NCCALCSIZE, but its
// generic PlatformWindow::window_decorations() still reports Server. That value
// is NOT evidence that Windows paints caption buttons. Linux keeps its existing
// decoration negotiation; do not add a second row to real server decorations.
fn application_controls(windows: bool, client_decorations: bool) -> bool {
    windows || client_decorations
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WindowAction {
    Move,
    ToggleMaximize,
    Minimize,
    Close,
}
pub type Dispatch = Rc<dyn Fn(WindowAction, &mut Window, &mut App)>;
struct DragState {
    pressed: Option<Point<Pixels>>,
}
impl Render for DragState {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
    }
}
fn attach_drag(
    element: Stateful<Div>,
    state_id: &'static str,
    dispatch: Dispatch,
    can_maximize: bool,
    window: &mut Window,
    cx: &mut App,
) -> Stateful<Div> {
    let state = window.use_keyed_state(state_id, cx, |_, _| DragState { pressed: None });
    let double = dispatch.clone();
    element
        .on_double_click(window.listener_for(
            &state,
            move |state, _: &gpui_kit::ClickEvent, window, cx| {
                state.pressed = None;
                cx.stop_propagation();
                if can_maximize {
                    double(WindowAction::ToggleMaximize, window, cx);
                }
            },
        ))
        .on_mouse_down(
            MouseButton::Left,
            window.listener_for(&state, |state, event: &gpui_kit::MouseDownEvent, _, _| {
                state.pressed = Some(event.position);
            }),
        )
        .on_mouse_up(
            MouseButton::Left,
            window.listener_for(&state, |state, _: &gpui_kit::MouseUpEvent, _, _| {
                state.pressed = None
            }),
        )
        .on_mouse_down_out(
            window.listener_for(&state, |state, _: &gpui_kit::MouseDownEvent, _, _| {
                state.pressed = None
            }),
        )
        .on_mouse_move(window.listener_for(
            &state,
            move |state, event: &gpui_kit::MouseMoveEvent, window, cx| {
                if event.pressed_button != Some(MouseButton::Left) {
                    state.pressed = None;
                    return;
                }
                if state.pressed.is_some_and(|start| {
                    (event.position.x - start.x).abs() + (event.position.y - start.y).abs()
                        >= px(3.)
                }) {
                    state.pressed = None;
                    dispatch(WindowAction::Move, window, cx);
                }
            },
        ))
}

fn drag_zone(
    id: &'static str,
    child: impl IntoElement,
    dispatch: Dispatch,
    can_maximize: bool,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let container = div()
        .id(id)
        .debug_selector(move || id.to_string())
        .h_full()
        .flex()
        .items_center();
    attach_drag(container, id, dispatch, can_maximize, window, cx)
        .child(child)
        .into_any_element()
}

/// Windows GPUI's `PlatformWindow::start_window_move` defaults to a no-op.
/// Route the drag through the native caption loop so Windows itself handles
/// moving, snap layouts and restore-from-maximized consistently.
#[cfg(target_os = "windows")]
pub fn begin_window_move(window: &mut Window) -> bool {
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    use std::ffi::c_void;
    type Hwnd = *mut c_void;
    const WM_NCLBUTTONDOWN: u32 = 0x00A1;
    const HTCAPTION: usize = 2;
    #[repr(C)]
    struct Point {
        x: i32,
        y: i32,
    }
    #[link(name = "user32")]
    unsafe extern "system" {
        fn ReleaseCapture() -> i32;
        fn GetCursorPos(point: *mut Point) -> i32;
        fn PostMessageW(hwnd: Hwnd, msg: u32, wparam: usize, lparam: isize) -> i32;
    }
    let Ok(handle) = window.window_handle() else {
        return false;
    };
    let RawWindowHandle::Win32(win32) = handle.as_raw() else {
        return false;
    };
    let hwnd = win32.hwnd.get() as Hwnd;
    if hwnd.is_null() {
        return false;
    }
    let mut cursor = Point { x: 0, y: 0 };
    // SAFETY: hwnd comes from this live GPUI window; cursor is a valid out pointer.
    // Post (not Send): SendMessage pumps a nested modal loop while the GPUI event
    // handler still holds its App borrow, which would panic on the first repaint.
    unsafe {
        ReleaseCapture();
        GetCursorPos(&mut cursor);
        let lparam = (((cursor.y as isize) & 0xFFFF) << 16) | ((cursor.x as isize) & 0xFFFF);
        PostMessageW(hwnd, WM_NCLBUTTONDOWN, HTCAPTION, lparam) != 0
    }
}
// Inline GPUI SVG, like the existing nav icons: no font fallback or new assets.
// Windows restore is two overlapping frames, not the old rounded-square glyph.
const MAXIMIZE_SVG: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 12 12" fill="none" stroke="currentColor" stroke-width="1"><rect x="1.5" y="1.5" width="9" height="9"/></svg>"#;
const RESTORE_SVG: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 12 12" fill="none" stroke="currentColor" stroke-width="1"><path d="M3.5 3.5V1.5H10.5V8.5H8.5M1.5 3.5H8.5V10.5H1.5Z"/></svg>"#;
fn maximize_icon(maximized: bool) -> AnyElement {
    gpui_kit::svg()
        .data(if maximized { RESTORE_SVG } else { MAXIMIZE_SVG })
        .size(px(12.))
        .text_color(theme::fg())
        .flex_shrink_0()
        .into_any_element()
}

/// The same actual control Button instances are drawn in the headless regression.
pub fn controls(
    maximized: bool,
    minimize: bool,
    maximize: bool,
    dispatch: Dispatch,
    cx: &App,
) -> AnyElement {
    let mut row = div().flex().h(px(HEIGHT)).flex_shrink_0();
    for (id, label, tooltip, action, enabled) in [
        (
            "window-minimize",
            "−",
            "最小化",
            WindowAction::Minimize,
            minimize,
        ),
        (
            "window-maximize",
            if maximized { "▢" } else { "□" },
            if maximized { "还原" } else { "最大化" },
            WindowAction::ToggleMaximize,
            maximize,
        ),
        ("window-close", "×", "关闭窗口", WindowAction::Close, true),
    ] {
        if !enabled {
            continue;
        }
        let callback = dispatch.clone();
        let close = action == WindowAction::Close;
        let fg = if close { theme::muted() } else { theme::fg() };
        row = row.child(
            Button::new(id)
                .debug_selector(move || id.to_string())
                .accessibility_id(id)
                .accessibility_label(tooltip)
                .when(cfg!(target_os = "windows"), |button| {
                    button.window_control_area(match action {
                        WindowAction::Minimize => WindowControlArea::Min,
                        WindowAction::ToggleMaximize => WindowControlArea::Max,
                        WindowAction::Close => WindowControlArea::Close,
                        WindowAction::Move => unreachable!("drag is not a caption button"),
                    })
                })
                .with_size(Size::Size(px(12.)))
                .compact()
                .custom(
                    ButtonCustomVariant::new(cx)
                        .color(rgba(0x00000000).into())
                        .foreground(fg.into())
                        .hover(if close {
                            rgba(0xe8112340).into()
                        } else {
                            theme::surface_hover().into()
                        })
                        .active(if close {
                            rgba(0xe8112373).into()
                        } else {
                            theme::surface_active().into()
                        }),
                )
                .w(px(34.))
                .flex_shrink_0()
                .h(px(HEIGHT))
                .min_h(px(HEIGHT))
                .rounded(px(0.))
                .when(
                    cfg!(target_os = "windows") && action == WindowAction::ToggleMaximize,
                    |button| button.child(maximize_icon(maximized)),
                )
                .when(
                    !(cfg!(target_os = "windows") && action == WindowAction::ToggleMaximize),
                    |button| button.label(label),
                )
                .tooltip(tooltip)
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .on_click(move |_, window, cx| {
                    cx.stop_propagation();
                    callback(action, window, cx);
                }),
        );
    }
    row.into_any_element()
}
/// A single integrated identity/session-tabs/control row; never an extra title line.
pub fn bar(
    header: AnyElement,
    tabs: AnyElement,
    client: bool,
    dispatch: Dispatch,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let client = application_controls(cfg!(target_os = "windows"), client);
    let supported = window.window_controls();
    let can_maximize = client && supported.maximize;
    let logo = drag_zone(
        "titlebar-logo-drag",
        div()
            .w(px(theme::SIDEBAR_W))
            .flex()
            .justify_center()
            .child(crate::icons::app_mark(20.)),
        dispatch.clone(),
        can_maximize,
        window,
        cx,
    );
    let space = drag_zone(
        "titlebar-empty-drag",
        div().w_full().h_full(),
        dispatch.clone(),
        can_maximize,
        window,
        cx,
    );
    div()
        .id("native-titlebar")
        .debug_selector(|| "native-titlebar".into())
        .relative()
        .w_full()
        .min_w_0()
        .flex()
        .items_center()
        .h(px(HEIGHT))
        .flex_shrink_0()
        .bg(theme::bg())
        .child(logo)
        .child(
            attach_drag(
                div()
                    .id("titlebar-header-drag")
                    .debug_selector(|| "titlebar-header-drag".into())
                    .w(px(theme::RESOURCE_RAIL_W))
                    .h_full()
                    .flex_shrink_0(),
                "titlebar-header-drag",
                dispatch.clone(),
                can_maximize,
                window,
                cx,
            )
            .child(header),
        )
        .child(
            attach_drag(
                div()
                    .id("titlebar-tabs")
                    .debug_selector(|| "titlebar-tabs".into())
                    .min_w_0()
                    .flex_shrink(1.)
                    .overflow_x_scroll()
                    .h_full(),
                "titlebar-tabs-drag",
                dispatch.clone(),
                can_maximize,
                window,
                cx,
            )
            .child(tabs),
        )
        .child(div().flex_1().min_w(px(32.)).h_full().child(space))
        .child(if client {
            controls(
                window.is_maximized(),
                supported.minimize,
                supported.maximize,
                dispatch,
                cx,
            )
        } else {
            div()
                .text_size(px(10.))
                .text_color(theme::meta())
                .child("系统边框")
                .into_any_element()
        })
        // Decorative separator does not steal one pixel of control hit height.
        .child(
            div()
                .absolute()
                .bottom_0()
                .left_0()
                .right_0()
                .h(px(1.))
                .bg(theme::border()),
        )
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::{Modifiers, MouseDownEvent, MouseUpEvent, TestAppContext, point};
    use gpui_kit as gpui;
    use std::cell::RefCell;
    struct Harness {
        width: f32,
        long_tabs: bool,
        events: Rc<RefCell<Vec<WindowAction>>>,
    }
    impl Render for Harness {
        fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            let events = self.events.clone();
            // TestWindow minimize/zoom are unimplemented; record dispatch only.
            // The exact same controls/bar draw as production; not a fake WM pass.
            let dispatch: Dispatch = Rc::new(move |action, _, _| events.borrow_mut().push(action));
            let bar = bar(
                div().child("会话").into_any_element(),
                div()
                    .child(if self.long_tabs {
                        "渲染测试页签".repeat(150)
                    } else {
                        "渲染测试页签".into()
                    })
                    .into_any_element(),
                application_controls(true, false), // Windows reports Server even with a hidden OS caption.
                dispatch,
                window,
                cx,
            );
            div()
                .tab_group()
                .w(px(self.width))
                .h(px(576.))
                .p(px(20.))
                .child(
                    div()
                        .relative()
                        .size_full()
                        .debug_selector(|| "test-inner-surface".into())
                        .child(
                            div()
                                .absolute()
                                .top_0()
                                .left_0()
                                .right_0()
                                .h(px(HEIGHT))
                                .child(bar),
                        )
                        .child(
                            div()
                                .absolute()
                                .bottom_0()
                                .left_0()
                                .right_0()
                                .h(px(22.))
                                .debug_selector(|| "test-footer".into())
                                .child("status"),
                        ),
                )
        }
    }
    #[gpui::test]
    fn real_titlebar_controls_drag_and_double_click_dispatch_once_without_overlap(
        cx: &mut TestAppContext,
    ) {
        cx.update(gpui::init);
        let events = Rc::new(RefCell::new(Vec::new()));
        let (_, cx) = cx.add_window_view({
            let events = events.clone();
            move |_, _| Harness {
                events,
                width: 1024.,
                long_tabs: false,
            }
        });
        cx.update(|window, cx| window.draw(cx).clear(cx));
        let bar = cx.debug_bounds("native-titlebar").unwrap();
        let surface = cx.debug_bounds("test-inner-surface").unwrap();
        assert_eq!(bar.size.height, px(30.));
        assert!(bar.right() <= surface.right());
        assert!(cx.debug_bounds("test-footer").unwrap().bottom() <= surface.bottom());
        for (id, expected) in [
            ("window-minimize", WindowAction::Minimize),
            ("window-maximize", WindowAction::ToggleMaximize),
            ("window-close", WindowAction::Close),
        ] {
            let bounds = cx.debug_bounds(id).unwrap();
            assert_eq!(bounds.size.height, px(30.));
            assert_eq!(bounds.size.width, px(34.));
            assert!(bounds.right() <= surface.right());
            assert!(bounds.top() >= bar.top() && bounds.bottom() <= bar.bottom());
            cx.simulate_mouse_move(bounds.center(), None, Modifiers::default());
            cx.update(|window, cx| window.draw(cx).clear(cx));
            let before = events.borrow().len();
            cx.simulate_mouse_down(bounds.center(), MouseButton::Left, Modifiers::default());
            cx.update(|window, cx| window.draw(cx).clear(cx));
            cx.simulate_mouse_up(bounds.center(), MouseButton::Left, Modifiers::default());
            cx.update(|window, cx| window.draw(cx).clear(cx));
            assert_eq!(
                &events.borrow()[before..],
                &[expected],
                "control must not initiate title drag"
            );
        }
        for zone_id in ["titlebar-header-drag", "titlebar-tabs", "titlebar-empty-drag"] {
            let zone = cx.debug_bounds(zone_id).unwrap();
            assert_eq!(zone.size.height, px(30.), "{zone_id} should span titlebar");
            let center = zone.center();
            let before = events.borrow().len();
            cx.simulate_mouse_down(center, MouseButton::Left, Modifiers::default());
            cx.simulate_mouse_move(
                center + point(px(10.), px(0.)),
                Some(MouseButton::Left),
                Modifiers::default(),
            );
            cx.simulate_mouse_up(
                center + point(px(10.), px(0.)),
                MouseButton::Left,
                Modifiers::default(),
            );
            assert_eq!(
                &events.borrow()[before..],
                &[WindowAction::Move],
                "{zone_id} must start a window move"
            );
        }
        let space = cx.debug_bounds("titlebar-empty-drag").unwrap();
        assert!(space.size.width >= px(32.));
        let center = space.center();
        let before = events.borrow().len();
        cx.simulate_event(MouseDownEvent {
            position: center,
            button: MouseButton::Left,
            modifiers: Modifiers::default(),
            click_count: 2,
            first_mouse: false,
        });
        cx.simulate_event(MouseUpEvent {
            position: center,
            button: MouseButton::Left,
            modifiers: Modifiers::default(),
            click_count: 2,
        });
        assert_eq!(&events.borrow()[before..], &[WindowAction::ToggleMaximize]);
        cx.update(|window, cx| {
            window.focus_next(cx);
            window.draw(cx).clear(cx);
            assert!(window.focused(cx).is_some());
        });
        eprintln!(
            "[titlebar-render-test] control_hit=34x30 integrated_row=30 inner_footer_in_bounds=true control_drag_isolation=true drag_and_double_click_dispatched=true native_wm_effect=NOT_TESTED"
        );
    }
    #[test]
    fn windows_transparent_caption_never_trusts_server_decoration_report() {
        assert!(application_controls(true, false));
        assert!(application_controls(true, true));
        assert!(application_controls(false, true));
        assert!(
            !application_controls(false, false),
            "real Linux server caption must not duplicate controls"
        );
    }

    #[gpui::test]
    fn windows_server_report_long_tabs_cannot_push_controls_outside_narrow_viewport(
        cx: &mut TestAppContext,
    ) {
        cx.update(gpui::init);
        for (scale, width) in [
            (1., 800.),
            (1., 960.),
            (1., 1280.),
            (2., 800.),
            (2., 960.),
            (2., 1280.),
        ] {
            let events = Rc::new(RefCell::new(Vec::new()));
            let (_, cx) = cx.add_window_view({
                let events = events.clone();
                move |_, _| Harness {
                    events,
                    width,
                    long_tabs: true,
                }
            });
            cx.simulate_scale_factor_change(scale);
            cx.update(|window, cx| window.draw(cx).clear(cx));
            assert_eq!(cx.update(|window, _| window.scale_factor()), scale);
            let bar = cx.debug_bounds("native-titlebar").unwrap();
            let surface = cx.debug_bounds("test-inner-surface").unwrap();
            assert!(bar.right() <= surface.right());
            let mut previous = bar.left();
            for (id, action) in [
                ("window-minimize", WindowAction::Minimize),
                ("window-maximize", WindowAction::ToggleMaximize),
                ("window-close", WindowAction::Close),
            ] {
                let bounds = cx
                    .debug_bounds(id)
                    .expect("Windows fallback must render every control");
                assert_eq!(bounds.size, gpui::size(px(34.), px(30.)));
                assert!(
                    bounds.left() >= previous && bounds.right() <= bar.right(),
                    "{id} outside {width}px viewport: {bounds:?}, {bar:?}"
                );
                previous = bounds.right();
                let before = events.borrow().len();
                cx.simulate_click(bounds.center(), Modifiers::default());
                cx.update(|window, cx| window.draw(cx).clear(cx));
                assert_eq!(
                    &events.borrow()[before..],
                    &[action],
                    "exactly one action, no title drag"
                );
            }
            cx.update(|window, _| window.remove_window());
        }
    }

    struct RestoreHarness;
    impl Render for RestoreHarness {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            controls(true, true, true, Rc::new(|_, _, _| {}), cx)
        }
    }
    #[gpui::test]
    fn restore_control_state_draws_without_duplicate_styles(cx: &mut TestAppContext) {
        cx.update(gpui::init);
        let (_, cx) = cx.add_window_view(|_, _| RestoreHarness);
        cx.update(|window, cx| window.draw(cx).clear(cx));
        let bounds = cx.debug_bounds("window-maximize").unwrap();
        cx.simulate_mouse_move(bounds.center(), None, Modifiers::default());
        cx.update(|window, cx| window.draw(cx).clear(cx));
        cx.simulate_click(bounds.center(), Modifiers::default());
        cx.update(|window, cx| window.draw(cx).clear(cx));
        assert_eq!(bounds.size.height, px(30.));
    }
}
