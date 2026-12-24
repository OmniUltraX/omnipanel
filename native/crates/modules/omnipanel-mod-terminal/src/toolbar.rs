//! Real terminal commands and local-only model state. Native PopupMenu owns
//! keyboard navigation, outside dismissal, focus and disabled item semantics.
use omnipanel_ui::tokens as theme;
use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::menu::{DropdownMenu, PopupMenuItem};
use gpui_kit::component::{Disableable, Icon, Sizable};
use gpui_kit::{
    AnyElement, App, InteractiveElement, IntoElement, ParentElement, Styled, Window, div, px,
};
use omnipanel_app_core::ai::TerminalInputMode;
use std::rc::Rc;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ToolbarAction {
    Interactive,
    External,
    Copy,
    Paste,
    Clear,
    Bottom,
    History,
    Search,
    Settings,
    ProviderSettings,
    Connect,
    Disconnect,
    Mock,
    Unconfigured,
    CopyCwd,
    MenuOpen(bool),
}
#[derive(Clone)]
pub struct ToolbarState {
    pub connected: bool,
    pub connecting: bool,
    pub transport: &'static str,
    pub busy: bool,
    pub pending: bool,
    pub model_locked: bool,
    pub mode: TerminalInputMode,
    pub mock: bool,
    pub configured_model: Option<String>,
    pub cwd: Option<String>,
    pub grid: String,
    pub can_copy: bool,
}
pub type Handler = Rc<dyn Fn(ToolbarAction, &mut Window, &mut App)>;
// PopupMenu paints tokens.accent for BOTH keyboard-selected and hovered rows.
// Keep the SDK's one internal hover implementation; never append .hover() to
// an instance (GPUI rejects duplicate hover styles at draw time).
pub const MENU_FOCUS_BG: u32 = 0xdbeafe;
pub const MENU_FOCUS_FG: u32 = 0x174ea6;
pub fn apply_menu_focus_theme(cx: &mut App) {
    let dark = theme::theme() == theme::ThemeVariant::Dark;
    let (bg, fg): (gpui_kit::Hsla, gpui_kit::Hsla) = if dark {
        (theme::accent_soft().into(), theme::fg().into())
    } else {
        (
            gpui_kit::rgb(MENU_FOCUS_BG).into(),
            gpui_kit::rgb(MENU_FOCUS_FG).into(),
        )
    };
    gpui_kit::component::Theme::update(cx, |t| {
        t.colors.accent = bg;
        t.colors.accent_foreground = fg;
    });
}

pub fn icon(name: &str) -> Icon {
    let path = match name {
        "terminal" => "M4 6l6 6-6 6M12 18h8",
        "copy" => "M9 9h11v11H9zM4 15V4h11",
        "paste" => "M9 5H5v16h14V5h-4M9 3h6v5H9z",
        "clear" => "M4 8h16M9 8V4h6v4M6 8l1 13h10l1-13",
        "folder" => "M3 6h7l2 3h9v12H3z",
        "shield" => "M12 3l8 3v6c0 5-8 9-8 9s-8-4-8-9V6zM8 12l3 3 5-6",
        "model" => "M12 3l2 6 7 3-7 2-2 7-2-7-7-2 7-3z",
        "down" => "M6 9l6 6 6-6",
        "more" => "M4 12h2M11 12h2M18 12h2",
        "connect" => "M7 3v6M17 3v6M5 9h14v5l-7 5-7-5zM12 19v3",
        "server" => "M3 3h18v7H3zM3 14h18v7H3zM6 6h2M6 17h2",
        "database" => "M3 6c0-5 18-5 18 0v12c0 5-18 5-18 0zM3 6c0 5 18 5 18 0M3 12c0 5 18 5 18 0",
        "cloud" => "M6 18a5 5 0 010-10 6 6 0 0111-1 5 5 0 012 11z",
        "box" => "M12 2l9 5v10l-9 5-9-5V7zM3 7l9 5 9-5M12 12v10",
        "activity" => "M2 12h5l3-9 4 18 3-9h5",
        "layout" => "M3 3h7v7H3zM14 3h7v7h-7zM3 14h7v7H3zM14 14h7v7h-7z",
        "device" => "M7 2h10v20H7zM11 18h2",
        "user" => "M8 7a4 4 0 118 0 4 4 0 01-8 0M4 22v-5c0-5 16-5 16 0v5",
        _ => "M4 4h16v16H4zM4 15h16",
    };
    let svg = format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><path d="{path}" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linejoin="round" stroke-linecap="round"/></svg>"#
    );
    Icon::default().data(svg.as_bytes()).size(px(14.))
}
fn button(id: &'static str, glyph: &str, tip: &'static str) -> Button {
    Button::new(id)
        .debug_selector(move || id.to_string())
        .compact()
        .xsmall()
        .ghost()
        .h(px(24.))
        .min_h(px(24.))
        .px(px(4.))
        .rounded(px(3.))
        .icon(icon(glyph))
        .tooltip(tip)
        .tab_stop(true)
}
fn item(
    text: &str,
    glyph: &str,
    action: ToolbarAction,
    disabled: bool,
    checked: bool,
    handler: &Handler,
) -> PopupMenuItem {
    let handler = handler.clone();
    PopupMenuItem::new(text.to_string())
        .icon(icon(glyph))
        .disabled(disabled)
        .checked(checked)
        .on_click(move |_, w, cx| handler(action, w, cx))
}
pub fn toolbar(state: ToolbarState, handler: Handler) -> AnyElement {
    let mode = state.mode;
    let mock = state.mock;
    let busy = state.busy;
    let locked = state.model_locked;
    let open = handler.clone();
    let modes = handler.clone();
    let mode_button = button(
        "terminal-mode",
        "terminal",
        "输入模式：直通在可信prompt识别请求；命令栏需发送，均逐命令审批",
    )
    .label(mode.zh_label())
    .child(icon("down"))
    .dropdown_menu(move |m, _, _| {
        m.max_w(px(320.))
            .max_h(px(280.))
            .scrollable(true)
            .item(item(
                "直通 · 终端输入",
                "terminal",
                ToolbarAction::Interactive,
                false,
                mode == TerminalInputMode::Interactive,
                &modes,
            ))
            .item(item(
                "命令栏 · 外部输入",
                "terminal",
                ToolbarAction::External,
                false,
                mode == TerminalInputMode::External,
                &modes,
            ))
    })
    .on_open_change(move |value, w, cx| open(ToolbarAction::MenuOpen(*value), w, cx));
    let open = handler.clone();
    let models = handler.clone();
    let model_button = button(
        "terminal-model",
        "model",
        "显示当前Provider/model；配置保存不联网，明确提交请求才发送；逐tool仍须批准",
    )
    .label(if mock {
        "本地模拟AI".to_owned()
    } else {
        state
            .configured_model
            .clone()
            .unwrap_or_else(|| "未配置 / 重填key".into())
    })
    .max_w(px(135.))
    .overflow_hidden()
    .child(icon("down"))
    .dropdown_menu(move |m, _, _| {
        m.max_w(px(330.))
            .max_h(px(280.))
            .scrollable(true)
            .label("Provider配置 · 仅内存key")
            .item(item(
                "本地模拟AI · 固定测试响应",
                "model",
                ToolbarAction::Mock,
                locked,
                mock,
                &models,
            ))
            .item(item(
                "未配置 · 不调用模型",
                "model",
                ToolbarAction::Unconfigured,
                locked,
                !mock,
                &models,
            ))
            .separator()
            .item(PopupMenuItem::new("外部模型 · 本版本未接入").disabled(true))
    })
    .on_open_change(move |value, w, cx| open(ToolbarAction::MenuOpen(*value), w, cx));
    let open = handler.clone();
    let actions = handler.clone();
    let cwd = state.cwd.is_some();
    let copy = state.can_copy;
    let connected = state.connected;
    let pending = state.pending;
    let operation = button(
        "terminal-operations",
        "more",
        "终端操作：终端设置 Ctrl+,；复制/粘贴/清屏/历史",
    )
    .dropdown_menu(move |m, _, _| {
        m.max_w(px(320.))
            .max_h(px(300.))
            .scrollable(true)
            .item(item(
                "复制选区  Ctrl+Shift+C",
                "copy",
                ToolbarAction::Copy,
                !copy,
                false,
                &actions,
            ))
            .item(item(
                "粘贴（不自动提交）",
                "paste",
                ToolbarAction::Paste,
                !connected,
                false,
                &actions,
            ))
            .item(item(
                "复制当前路径",
                "folder",
                ToolbarAction::CopyCwd,
                !cwd,
                false,
                &actions,
            ))
            .separator()
            .item(item(
                "清屏 · Readline Ctrl+L",
                "clear",
                ToolbarAction::Clear,
                !connected || busy || pending,
                false,
                &actions,
            ))
            .item(item(
                "滚至底部",
                "down",
                ToolbarAction::Bottom,
                !connected,
                false,
                &actions,
            ))
            .item(item(
                "命令历史  Ctrl+R",
                "terminal",
                ToolbarAction::History,
                !connected || busy || pending,
                false,
                &actions,
            ))
            .item(item(
                "查找文档  Ctrl+F",
                "activity",
                ToolbarAction::Search,
                busy,
                false,
                &actions,
            ))
            .separator()
            .item(item(
                "终端设置  Ctrl+,",
                "terminal",
                ToolbarAction::Settings,
                false,
                false,
                &actions,
            ))
            .item(item(
                "AI Provider配置 · 保存不联网",
                "terminal",
                ToolbarAction::ProviderSettings,
                false,
                false,
                &actions,
            ))
    })
    .on_open_change(move |value, w, cx| open(ToolbarAction::MenuOpen(*value), w, cx));
    let open = handler.clone();
    let security = button(
        "terminal-safety",
        "shield",
        "审批保护：每条AI命令都需明确确认，不提供自动执行",
    )
    .dropdown_menu(|m, _, _| {
        m.max_w(px(290.))
            .item(
                PopupMenuItem::new("逐命令确认 · 强制启用")
                    .checked(true)
                    .disabled(true),
            )
            .item(PopupMenuItem::new("自动执行 · 未提供").disabled(true))
    })
    .on_open_change(move |value, w, cx| open(ToolbarAction::MenuOpen(*value), w, cx));
    let connect = handler.clone();
    let path = state.cwd.clone();
    let copy_path = handler.clone();
    div()
        .h(px(theme::TOOLBAR_H))
        .w_full()
        .flex_shrink_0()
        .flex()
        .items_center()
        .gap(px(4.))
        .px(px(8.))
        .bg(theme::bg())
        .border_b_1()
        .border_color(theme::border())
        .child(
            button(
                "terminal-link",
                "connect",
                if connected || state.connecting {
                    "断开/取消当前会话"
                } else {
                    "连接当前Local/SSH会话；SSH需显式认证和主机指纹确认"
                },
            )
            .on_click(move |_, w, cx| {
                connect(
                    if connected || state.connecting {
                        ToolbarAction::Disconnect
                    } else {
                        ToolbarAction::Connect
                    },
                    w,
                    cx,
                )
            }),
        )
        .child(
            div()
                .flex_shrink_0()
                .text_size(px(9.))
                .text_color(theme::success())
                .child(if state.connecting {
                    "连接中"
                } else {
                    state.transport
                }),
        )
        .child(
            div().flex_1().min_w_0().overflow_hidden().child(
                button(
                    "terminal-path",
                    "folder",
                    "会话OSC7真实路径；点击只复制路径，不浏览或切目录",
                )
                .max_w_full()
                .disabled(path.is_none())
                .label(crate::presentation::short_path(
                    path.as_deref().unwrap_or("路径未知"),
                    24,
                ))
                .tooltip(path.unwrap_or_else(|| "路径未知，尚无会话OSC7报告".into()))
                .on_click(move |_, w, cx| copy_path(ToolbarAction::CopyCwd, w, cx)),
            ),
        )
        .child(security)
        .child(model_button)
        .child(mode_button)
        .child(
            div()
                .max_w(px(110.))
                .min_w_0()
                .truncate()
                .text_size(px(10.))
                .text_color(theme::muted())
                .child(state.grid),
        )
        .child(operation)
        .child(
            button(
                "terminal-files",
                "folder",
                "文件浏览未迁移，本终端版本不可用",
            )
            .disabled(true),
        )
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui_kit as gpui;
    use gpui_kit::{
        AppContext, Bounds, Context, Modifiers, MouseButton, Render, TestAppContext,
        VisualTestContext, WindowBounds, WindowOptions, point, size,
    };
    use std::cell::{Cell, RefCell};
    struct Harness {
        state: ToolbarState,
        actions: Rc<RefCell<Vec<ToolbarAction>>>,
        width: f32,
        menu_open: Rc<Cell<bool>>,
        root_keys: Rc<Cell<usize>>,
    }
    impl Render for Harness {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            let actions = self.actions.clone();
            let menu_open = self.menu_open.clone();
            let cwd = self.state.cwd.clone();
            div()
                .w(px(self.width))
                .h(px(400.))
                // Same early gate as NativeApp's root PTY fallback. No menu
                // keystroke may escape to the fallback sink after activation.
                .on_key_down(cx.listener(|this, _, _, _| {
                    if !this.menu_open.get() {
                        this.root_keys.set(this.root_keys.get() + 1);
                    }
                }))
                .child(toolbar(
                    self.state.clone(),
                    Rc::new(move |a, _, cx| {
                        if let ToolbarAction::MenuOpen(open) = a {
                            menu_open.set(open);
                        }
                        if a == ToolbarAction::CopyCwd {
                            if let Some(path) = &cwd {
                                cx.write_to_clipboard(gpui::ClipboardItem::new_string(
                                    path.clone(),
                                ));
                            }
                        }
                        actions.borrow_mut().push(a);
                    }),
                ))
        }
    }
    #[gpui::test]
    fn actual_toolbar_dropdown_keyboard_dismissal_disabled_and_bounds(cx: &mut TestAppContext) {
        cx.update(|cx| {
            gpui::init(cx);
            gpui::component::Theme::change(gpui::component::ThemeMode::Light, None, cx);
            let t = gpui::component::Theme::global(cx);
            eprintln!(
                "[menu-paint-before] accent={:?} foreground={:?}",
                t.tokens.accent, t.accent_foreground
            );
            apply_menu_focus_theme(cx);
            let t = gpui::component::Theme::global(cx);
            assert_eq!(t.tokens.accent.color, gpui::rgb(MENU_FOCUS_BG).into());
            assert_eq!(t.accent_foreground, gpui::rgb(MENU_FOCUS_FG).into());
        });
        for width in [512., 736., 976.] {
            let actions = Rc::new(RefCell::new(Vec::new()));
            let state = ToolbarState {
                connected: true,
                connecting: false,
                transport: "测试SSH",
                busy: false,
                pending: false,
                model_locked: false,
                mode: TerminalInputMode::Interactive,
                mock: true,
                configured_model: None,
                cwd: Some("/tmp/public-fixture-with-long-name".into()),
                grid: "bash · linux · 99×28".into(),
                can_copy: false,
            };
            let a = actions.clone();
            let menu_open = Rc::new(Cell::new(false));
            let root_keys = Rc::new(Cell::new(0));
            let opened = menu_open.clone();
            let keys = root_keys.clone();
            // gpui-kit 1.0 (gpui 0.3.0): open_window is async; tests open the
            // window synchronously through TestAppContext::open_window.
            let handle = cx.open_window(
                size(px(1024.), px(576.)),
                move |_, _cx| Harness {
                    state,
                    actions: a,
                    width,
                    menu_open: opened,
                    root_keys: keys,
                },
            );
            let any_handle: gpui::AnyWindowHandle = handle.into();
            let mut window = VisualTestContext::from_window(any_handle, cx);
            window.update(|w, cx| w.draw(cx).clear(cx));
            for id in [
                "terminal-link",
                "terminal-mode",
                "terminal-model",
                "terminal-operations",
                "terminal-files",
            ] {
                let b = window.debug_bounds(id).unwrap();
                assert!(
                    b.right() <= px(width) + px(1.),
                    "{id} outside {width}: {b:?}"
                );
                assert_eq!(b.size.height, px(24.));
            }
            let click = |window: &mut VisualTestContext, id: &'static str| {
                let p = window.debug_bounds(id).unwrap().center();
                window.simulate_mouse_down(p, MouseButton::Left, Modifiers::default());
                window.simulate_mouse_up(p, MouseButton::Left, Modifiers::default());
                window.update(|w, cx| w.draw(cx).clear(cx));
            };
            click(&mut window, "terminal-mode");
            assert!(menu_open.get());
            let popup_focus = window.update(|w, cx| {
                w.focused(cx)
                    .expect("open popup must own real keyboard focus")
            });
            let selected_row = |window: &mut VisualTestContext| {
                window.update(|w, cx| {
                    w.draw(cx).clear(cx);
                    let blue = gpui::solid_background(gpui::rgb(MENU_FOCUS_BG));
                    let mut bounds = w
                        .painted_quads()
                        .into_iter()
                        .filter(|q| q.background == blue && q.bounds.size.width.0 > 100.)
                        .map(|q| q.bounds)
                        .collect::<Vec<_>>();
                    // gpui 0.3 会把同一选中填充画成多个完全相同的 quad（分层），
                    // 按几何去重后再断言“只选中了一行”。
                    bounds.sort_by(|a, b| {
                        a.top()
                            .0
                            .partial_cmp(&b.top().0)
                            .unwrap_or(std::cmp::Ordering::Equal)
                            .then(
                                a.left()
                                    .0
                                    .partial_cmp(&b.left().0)
                                    .unwrap_or(std::cmp::Ordering::Equal),
                            )
                    });
                    bounds.dedup();
                    bounds
                })
            };
            // Move pointer away: keyboard feedback must not be a stationary
            // mouse hover masking selected_index changes.
            window.simulate_mouse_move(point(px(5.), px(350.)), None, Modifiers::default());
            window.simulate_keystrokes("down");
            let first = selected_row(&mut window);
            assert_eq!(
                first.len(),
                1,
                "selected first row must paint blue: {first:?}"
            );
            window.simulate_keystrokes("down");
            let second = selected_row(&mut window);
            assert_eq!(second.len(), 1);
            assert!(
                second[0].top() > first[0].top(),
                "Down must MOVE visible selected fill"
            );
            window.simulate_keystrokes("up");
            assert_eq!(
                selected_row(&mut window),
                first,
                "Up restores first visible row"
            );
            window.simulate_keystrokes("down");
            assert_eq!(selected_row(&mut window), second);
            assert!(
                window.update(|w, _| popup_focus.is_focused(w)),
                "arrow navigation retains popup focus"
            );
            window.simulate_keystrokes("enter");
            window.update(|w, cx| w.draw(cx).clear(cx));
            assert!(!menu_open.get());
            assert_eq!(
                root_keys.get(),
                0,
                "menu keyboard must not reach PTY fallback"
            );
            // Same native palette is actually painted on hover, not just stored.
            click(&mut window, "terminal-mode");
            let scale = window.update(|w, _| w.scale_factor());
            let hovered = first[0].center();
            window.simulate_mouse_move(
                point(px(hovered.x.0 / scale), px(hovered.y.0 / scale)),
                None,
                Modifiers::default(),
            );
            assert_eq!(
                selected_row(&mut window),
                first,
                "hover and keyboard share visible fill"
            );
            window.simulate_keystrokes("escape");
            eprintln!(
                "[menu-paint-input] width={width} first={first:?} second={second:?} up_down_moved=true hover_same=true root_fallback_keys={}",
                root_keys.get()
            );
            assert!(
                actions.borrow().contains(&ToolbarAction::External),
                "actual dropdown Enter must dispatch external: {:?}",
                actions.borrow()
            );
            click(&mut window, "terminal-model");
            window.simulate_keystrokes("down down enter");
            assert!(
                actions.borrow().contains(&ToolbarAction::Unconfigured),
                "local model configuration is a real action"
            );
            click(&mut window, "terminal-model");
            window.simulate_keystrokes("escape");
            assert!(actions.borrow().contains(&ToolbarAction::MenuOpen(false)));
            let before = actions.borrow().len();
            click(&mut window, "terminal-files");
            assert_eq!(
                actions.borrow().len(),
                before,
                "disabled file entry has no action"
            );
            click(&mut window, "terminal-operations");
            window.simulate_mouse_move(point(px(5.), px(350.)), None, Modifiers::default());
            // Copy disabled: first Down=Paste, second Down=CopyCwd. Enter
            // writes a real TestPlatform clipboard item, never a PTY byte.
            window.simulate_keystrokes("down down enter");
            assert_eq!(
                actions.borrow().last(),
                Some(&ToolbarAction::MenuOpen(false))
            );
            assert!(actions.borrow().contains(&ToolbarAction::CopyCwd));
            assert_eq!(
                window.update(|_, cx| cx.read_from_clipboard().and_then(|v| v.text())),
                Some("/tmp/public-fixture-with-long-name".into())
            );
            assert_eq!(root_keys.get(), 0);
            click(&mut window, "terminal-operations");
            window.simulate_mouse_down(
                point(px(5.), px(350.)),
                MouseButton::Left,
                Modifiers::default(),
            );
            window.simulate_mouse_up(
                point(px(5.), px(350.)),
                MouseButton::Left,
                Modifiers::default(),
            );
            window.update(|w, cx| w.draw(cx).clear(cx));
            assert_eq!(
                actions.borrow().last(),
                Some(&ToolbarAction::MenuOpen(false)),
                "outside click closes real native popup"
            );
        }
    }
}
