//! Actual GPUI buttons, explicit instance style after variant/theme defaults.
use omnipanel_ui::tokens as theme;
use gpui_kit::component::button::{Button, ButtonCustomVariant, ButtonVariants};
use gpui_kit::component::{Sizable, Size};
use gpui_kit::{
    canvas, div, px, rgb, AnyElement, App, InteractiveElement, IntoElement, ParentElement,
    StatefulInteractiveElement, Styled,
};
use omnipanel_app_core::{AiTimelineTurn, ConfirmState};
thread_local! {
    static ACTION_BOUNDS: std::cell::RefCell<std::collections::HashMap<&'static str, gpui_kit::Bounds<gpui_kit::Pixels>>> = Default::default();
}
pub const ACTION_HEIGHT: f32 = 24.;
pub const ACTION_RADIUS: f32 = 3.;
pub fn action_button(id: &'static str, label: &'static str, primary: bool, cx: &App) -> Button {
    let bg = if primary {
        theme::accent()
    } else {
        theme::surface()
    };
    let hover = if primary {
        theme::accent_hover()
    } else {
        theme::surface_hover()
    };
    let active = if primary {
        theme::accent_active()
    } else {
        theme::surface_active()
    };
    let fg = if primary { rgb(0xffffff) } else { theme::fg() };
    Button::new(id).accessibility_id(id).accessibility_label(label).with_size(Size::Size(px(12.))).compact()
        .custom(ButtonCustomVariant::new(cx).color(bg.into()).foreground(fg.into()).hover(hover.into()).active(active.into()))
        .relative().h(px(ACTION_HEIGHT)).min_h(px(ACTION_HEIGHT)).px(px(8.)).rounded(px(ACTION_RADIUS))
        .border_1().border_color(if primary { bg } else { theme::border() })
        // Button::render owns the one hover/active registration. CustomVariant
        // supplies its colors; registering InteractiveElement::hover here too
        // panics at div.rs:867, including when rendering disabled buttons.
        .bg(bg).text_color(fg)
        .label(label)
        .child(canvas(move |bounds,_,_| {
            if std::env::var_os("OMNIPANEL_NATIVE_FIXTURE_INPUT_TRACE").is_some() {
                ACTION_BOUNDS.with(|last| {
                    let mut last = last.borrow_mut();
                    if last.get(id) != Some(&bounds) {
                        last.insert(id,bounds);
                        eprintln!("[terminal-action-layout] id={id} content_probe_bounds={bounds:?} requested_hit_h_px=24 radius_px=3");
                    }
                });
            }
        }, |_,_,_,_| {}).absolute().inset_0().size_full())
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui_kit::component::Theme;
    #[test]
    fn legacy_color_edit_leaves_authoritative_paint_token_unchanged() {
        let mut t = Theme::default();
        let old = t.tokens.button_primary;
        t.colors.button_primary = theme::accent().into();
        assert_eq!(t.tokens.button_primary, old);
        assert_ne!(
            t.tokens.button_primary.color, t.colors.button_primary,
            "this is precisely why legacy .colors + sync_base painted black"
        );
        t.tokens.button_primary = t.colors.button_primary.into();
        assert_eq!(t.tokens.button_primary.color, theme::accent().into());
        assert_eq!((ACTION_HEIGHT, ACTION_RADIUS), (24., 3.));
    }
}

/// The same pending frame drawn by NativeApp and the mock-platform render test.
pub fn pending_card(actions: impl IntoElement) -> AnyElement {
    div()
        .flex()
        .flex_col()
        .gap(px(theme::SP_1))
        .px(px(theme::SP_2))
        .py(px(6.))
        .rounded(px(theme::RADIUS))
        .border_1()
        .border_color(theme::approval_border())
        .bg(theme::surface())
        .child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .child(
                    div()
                        .flex_1()
                        .text_size(px(theme::FONT_SIZE_SM))
                        .text_color(theme::accent())
                        .child("AI  待确认"),
                )
                .child(
                    div()
                        .text_size(px(theme::FONT_SIZE_XS))
                        .text_color(theme::meta())
                        .child("将在当前会话执行"),
                ),
        )
        .child(actions)
        .into_any_element()
}

/// Executed/cancelled historical card; no pending actions are manufactured.
pub fn static_card(turn: &AiTimelineTurn) -> AnyElement {
    static_card_selectable(turn, None)
}
pub fn static_card_selectable(
    turn: &AiTimelineTurn,
    scope: Option<&crate::selection::SelectionScope>,
) -> AnyElement {
    let state = match turn.confirm {
        ConfirmState::Approved => "命令",
        ConfirmState::Cancelled => "已取消 · 未写入终端",
        ConfirmState::Pending => "待确认",
        ConfirmState::None => "",
    };
    let cmd = turn.command.clone().unwrap_or_default();
    div()
        .flex()
        .flex_col()
        .gap(px(theme::SP_1))
        .px(px(theme::SP_2))
        .py(px(6.))
        .rounded(px(theme::RADIUS))
        .border_1()
        .border_color(theme::border())
        .bg(theme::surface())
        .child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .child(
                    div()
                        .flex_1()
                        .text_size(px(theme::FONT_SIZE_SM))
                        .text_color(theme::muted())
                        .child(crate::selection::label(
                            scope,
                            3,
                            format!("AI  {state}"),
                        )),
                )
                .child(
                    div()
                        .text_size(px(theme::FONT_SIZE_XS))
                        .text_color(theme::meta())
                        .child(turn.target_hint.clone()),
                ),
        )
        .child(
            div().flex().flex_row().child(
                div()
                    .max_w(px(500.))
                    .font_family(theme::MONO_FONT)
                    .text_size(px(theme::FONT_SIZE))
                    .text_color(theme::fg())
                    .px(px(theme::SP_2))
                    .py(px(theme::SP_1))
                    .rounded(px(theme::RADIUS))
                    .bg(theme::code_bg())
                    .child(crate::selection::label(scope, 4, cmd)),
            ),
        )
        .into_any_element()
}

/// Single compact status row by default. PTY history remains authoritative;
/// repeated command/output/reply text exists only in the opt-in disclosure.
pub fn execution_result_block(
    turn: &AiTimelineTurn,
    toggle: Button,
    detail_id: String,
) -> AnyElement {
    execution_result_selectable(turn, toggle, detail_id, None)
}
pub fn execution_result_selectable(
    turn: &AiTimelineTurn,
    toggle: Button,
    detail_id: String,
    scope: Option<&crate::selection::SelectionScope>,
) -> AnyElement {
    let mut block = div()
        .debug_selector(|| "execution-result".into())
        .max_w(px(546.))
        .min_w_0()
        .flex()
        .flex_col()
        .flex_shrink_0()
        .mx(px(theme::SP_3))
        .my(px(theme::SP_1))
        .gap(px(theme::SP_1))
        .text_size(px(theme::FONT_SIZE_SM))
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(theme::SP_2))
                .min_h(px(24.))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .line_height(px(17.))
                        .text_color(theme::accent())
                        .child(crate::selection::label(
                            scope,
                            0,
                            crate::presentation::result_summary(turn),
                        )),
                )
                .child(toggle.label(if turn.details_expanded {
                    "收起详情 ▾"
                } else {
                    "执行详情 ▸"
                })),
        );
    if turn.details_expanded {
        let mut body = div().flex().flex_col().gap(px(theme::SP_2)).flex_shrink_0();
        for (label, text) in crate::presentation::execution_detail_sections(turn) {
            body = body.child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(2.))
                    .child(
                        div()
                            .text_color(theme::muted())
                            .text_size(px(theme::FONT_SIZE_XS))
                            .child(label),
                    )
                    .child(
                        div()
                            .font_family(theme::MONO_FONT)
                            .line_height(px(17.))
                            .text_color(theme::fg())
                            .child(text),
                    ),
            );
        }
        block = block.child(
            div()
                .id(detail_id)
                .debug_selector(|| "execution-result-details".into())
                .min_h_0()
                .max_h(px(180.))
                .overflow_y_scroll()
                .border_1()
                .border_color(theme::border())
                .rounded(px(theme::RADIUS))
                .bg(theme::code_bg())
                .px(px(theme::SP_2))
                .py(px(6.))
                .child(body),
        );
    }
    block.into_any_element()
}

/// The component owns hover/active registration, just like action_button.
pub fn execution_details_button(id: String) -> Button {
    Button::new(id)
        .with_size(Size::Size(px(12.)))
        .compact()
        .ghost()
        .h(px(24.))
        .min_h(px(24.))
        .px(px(4.))
        .rounded(px(theme::RADIUS))
        .text_color(theme::accent())
        .tab_stop(false)
}

#[cfg(test)]
mod render_tests {
    // TestAppContext uses GPUI's in-memory TestPlatform, not the Linux desktop.
    use super::*;
    use gpui::{
        Context, KeyDownEvent, KeyUpEvent, Keystroke, Modifiers, MouseButton, Render,
        TestAppContext, Window,
    };
    use gpui_kit as gpui;
    use gpui_kit::component::Disableable;
    use std::{cell::Cell, rc::Rc};

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    enum Phase {
        Pending,
        Executed,
        Cancelled,
        Disabled,
    }

    struct CardHarness {
        phase: Phase,
        clicks: Rc<Cell<usize>>,
    }

    impl Render for CardHarness {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            let disabled = self.phase == Phase::Disabled;
            let make_button = |id, label, primary| {
                let clicks = self.clicks.clone();
                action_button(id, label, primary, cx)
                    .debug_selector(move || id.to_string())
                    .disabled(disabled)
                    .on_click(move |_, _, _| clicks.set(clicks.get() + 1))
            };
            let mut turn = AiTimelineTurn::start("本地模拟渲染回归（不执行命令）");
            turn.on_proposed("echo MOCK-ROUND8-FIRST");
            let card = match self.phase {
                Phase::Pending | Phase::Disabled => pending_card(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(8.))
                        .child(
                            div()
                                .font_family(theme::MONO_FONT)
                                .child("echo MOCK-ROUND8-FIRST"),
                        )
                        .child(make_button("ai-approve", "同意并执行", true))
                        .child(make_button("ai-cancel", "取消", false)),
                ),
                Phase::Executed => {
                    turn.on_approved();
                    turn.on_execution_finished(Some(0));
                    static_card(&turn)
                }
                Phase::Cancelled => {
                    turn.on_cancelled();
                    static_card(&turn)
                }
            };
            div()
                .tab_group()
                .flex()
                .flex_col()
                .w(px(650.))
                .gap(px(8.))
                .child(card)
                .child(div().flex().child(make_button("ai-send", "发送", true)))
        }
    }

    /// Actual Button::render + shared card layout/prepaint/paint, then hover,
    /// active, mouse-up and focus/key dispatch. No model-only pass substitute.
    #[gpui::test]
    fn real_card_states_draw_and_keep_actions_interactive(cx: &mut TestAppContext) {
        cx.update(gpui::init);
        for phase in [
            Phase::Pending,
            Phase::Executed,
            Phase::Cancelled,
            Phase::Disabled,
        ] {
            let clicks = Rc::new(Cell::new(0));
            let (_, cx) = cx.add_window_view({
                let clicks = clicks.clone();
                move |_, _| CardHarness { phase, clicks }
            });
            cx.update(|window, cx| window.draw(cx).clear(cx));
            let pending = matches!(phase, Phase::Pending | Phase::Disabled);
            for id in ["ai-approve", "ai-cancel", "ai-send"] {
                let bounds = cx.debug_bounds(id);
                if !pending && id != "ai-send" {
                    assert!(bounds.is_none(), "{phase:?} must not retain {id}");
                    continue;
                }
                let bounds = bounds.expect("real button is painted");
                assert_eq!(
                    bounds.size.height,
                    px(ACTION_HEIGHT),
                    "{phase:?} {id} actual hit height"
                );
                assert!(bounds.size.width >= px(24.));
                let point = bounds.center();
                cx.simulate_mouse_move(point, None, Modifiers::default());
                cx.update(|window, cx| window.draw(cx).clear(cx));
                cx.simulate_mouse_down(point, MouseButton::Left, Modifiers::default());
                cx.update(|window, cx| window.draw(cx).clear(cx));
                cx.simulate_mouse_up(point, MouseButton::Left, Modifiers::default());
                cx.update(|window, cx| window.draw(cx).clear(cx));
            }
            let mouse_clicks = if phase == Phase::Disabled {
                0
            } else if pending {
                3
            } else {
                1
            };
            assert_eq!(
                clicks.get(),
                mouse_clicks,
                "{phase:?} pointer actions exactly once"
            );
            cx.update(|window, cx| {
                window.focus_next(cx);
                window.draw(cx).clear(cx);
                assert_eq!(window.focused(cx).is_some(), phase != Phase::Disabled);
            });
            // Component activation consumes raw key down/up; simulate_keystrokes
            // prefers text input, so it does not exercise this action binding.
            for key in ["enter", "space"] {
                let keystroke = Keystroke::parse(key).unwrap();
                cx.simulate_event(KeyDownEvent {
                    keystroke: keystroke.clone(),
                    is_held: false,
                    prefer_character_input: false,
                });
                cx.update(|window, cx| window.draw(cx).clear(cx));
                cx.simulate_event(KeyUpEvent { keystroke });
                cx.update(|window, cx| window.draw(cx).clear(cx));
            }
            cx.update(|window, cx| window.draw(cx).clear(cx));
            assert_eq!(
                clicks.get(),
                mouse_clicks + if phase == Phase::Disabled { 0 } else { 2 },
                "{phase:?} keyboard/disabled actions"
            );
            eprintln!(
                "[terminal-render-test] phase={phase:?} actual_hit_height_px=24 hover_press_release_drawn=true mouse_actions={mouse_clicks} total_actions={} focused={} pending_actions_present={pending}",
                clicks.get(),
                phase != Phase::Disabled
            );
        }
    }
}

#[cfg(test)]
mod result_render_tests {
    use super::*;
    use gpui::{Context, Modifiers, Render, TestAppContext, Window};
    use gpui_kit as gpui;
    use omnipanel_app_core::inline_ai::ExecutionResult;
    struct ResultHarness(AiTimelineTurn);
    impl Render for ResultHarness {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            let toggle = execution_details_button("test-result-toggle".into())
                .debug_selector(|| "test-result-toggle".into())
                .on_click(cx.listener(|this, _, _, cx| {
                    this.0.details_expanded = !this.0.details_expanded;
                    cx.notify();
                }));
            div().w(px(600.)).child(execution_result_block(
                &self.0,
                toggle,
                "test-execution-details".into(),
            ))
        }
    }
    #[gpui::test]
    fn actual_result_disclosure_is_compact_collapsed_and_bounded_expanded(cx: &mut TestAppContext) {
        cx.update(gpui::init);
        for exit in [0, 7] {
            let mut turn = AiTimelineTurn::start("公开渲染回归");
            turn.on_proposed("echo PRESENTATION_ONLY");
            turn.on_approved();
            turn.result = Some(ExecutionResult {
                exit_code: exit,
                output: "captured line\n".repeat(500),
                truncated: false,
            });
            turn.followup = "reply record\n".repeat(500);
            let (view, cx) = cx.add_window_view(move |_, _| ResultHarness(turn));
            cx.update(|window, cx| window.draw(cx).clear(cx));
            let collapsed = cx.debug_bounds("execution-result").unwrap();
            assert_eq!(
                collapsed.size.height,
                px(24.),
                "default row must not reserve preview/detail whitespace"
            );
            assert!(cx.debug_bounds("execution-result-details").is_none());
            let button = cx.debug_bounds("test-result-toggle").unwrap();
            assert_eq!(button.size.height, px(24.));
            cx.simulate_click(button.center(), Modifiers::default());
            cx.update(|window, cx| window.draw(cx).clear(cx));
            assert!(cx.update(|_, cx| view.read(cx).0.details_expanded));
            let body = cx.debug_bounds("execution-result-details").unwrap();
            assert!(body.size.height <= px(180.));
            assert!(body.size.height > px(0.));
            assert!(body.right() <= collapsed.right());
            cx.simulate_click(button.center(), Modifiers::default());
            cx.update(|window, cx| window.draw(cx).clear(cx));
            assert!(!cx.update(|_, cx| view.read(cx).0.details_expanded));
            assert!(cx.debug_bounds("execution-result-details").is_none());
            assert_eq!(
                cx.debug_bounds("execution-result").unwrap().size.height,
                collapsed.size.height
            );
            eprintln!(
                "[result-render-test] exit={exit} collapsed_height_px=24 expanded_viewport_max_px=180 toggle_roundtrip=true"
            );
        }
    }
}
