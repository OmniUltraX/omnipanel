//! Discoverable normal UI for the real migrated terminal font/cursor/scrollback/scope subset.
use super::NativeApp;
use crate::{terminal_controls::action_button, terminal_typography::TerminalTypography, theme};
use gpui_kit::component::input::{Input, InputState};
use gpui_kit::prelude::*;
use gpui_kit::*;
use omnipanel_app_core::terminal_settings::{
    self as store, CursorStyle, SCROLLBACK_OPTIONS, TerminalSettings,
};
pub(super) struct SettingsUiState {
    pub open: bool,
    pub applied: TerminalSettings,
    pub error: Option<String>,
    pub family: Entity<InputState>,
    pub size: Entity<InputState>,
    pub line: Entity<InputState>,
    pub root: Entity<InputState>,
    pub cursor_style: CursorStyle,
    pub cursor_blink: bool,
    pub scrollback_lines: u32,
    pub copy_on_select: bool,
    pub history_persist: bool,
    pub env: Option<String>,
    pub fonts: Vec<String>,
}
impl SettingsUiState {
    pub fn new(root: &std::path::Path, window: &mut Window, cx: &mut Context<NativeApp>) -> Self {
        let (applied, error) = match store::load(root) {
            Ok(s) => (s, None),
            Err(e) => (
                TerminalSettings::default(),
                Some(format!("{e}；暂用默认，只有明确保存才替换设置文件")),
            ),
        };
        let names = cx.text_system().all_font_names();
        let fonts = [
            "DejaVu Sans Mono",
            "Liberation Mono",
            "Cascadia Code",
            "IBM Plex Mono",
            "Fira Code",
            "JetBrains Mono",
            "Source Code Pro",
            "Space Mono",
        ]
        .iter()
        .filter(|n| names.iter().any(|v| v.as_str() == **n))
        .map(|s| (*s).to_owned())
        .collect();
        Self {
            open: false,
            cursor_style: applied.cursor_style,
            cursor_blink: applied.cursor_blink,
            scrollback_lines: applied.scrollback_lines,
            copy_on_select: applied.copy_on_select,
            history_persist: applied.history_persist,
            applied,
            error,
            env: std::env::var_os("OMNIPANEL_NATIVE_COMPLETION_ROOT")
                .map(|v| v.to_string_lossy().into_owned()),
            fonts,
            family: cx.new(|cx| InputState::new(window, cx)),
            size: cx.new(|cx| InputState::new(window, cx)),
            line: cx.new(|cx| InputState::new(window, cx)),
            root: cx.new(|cx| InputState::new(window, cx)),
        }
    }
}
impl NativeApp {
    fn settings_draft(
        &mut self,
        s: &TerminalSettings,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        for (field, value) in [
            (&self.settings.family, s.font_family.clone()),
            (&self.settings.size, s.font_size.to_string()),
            (&self.settings.line, s.line_height.to_string()),
            (
                &self.settings.root,
                s.completion_root
                    .as_ref()
                    .map(|p| p.display().to_string())
                    .unwrap_or_default(),
            ),
        ] {
            field.update(cx, |i, cx| i.set_value(value, window, cx));
        }
        self.settings.cursor_style = s.cursor_style;
        self.settings.cursor_blink = s.cursor_blink;
        self.settings.scrollback_lines = s.scrollback_lines;
        self.settings.copy_on_select = s.copy_on_select;
        self.settings.history_persist = s.history_persist;
    }
    pub(super) fn open_terminal_settings(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.provider_settings.open
            || self.add_dialog_open
            || self.auth_dialog_tab.is_some()
            || self.hostkey_pending.is_some()
        {
            return;
        }
        self.dismiss_completion();
        self.history.open = false;
        self.search.open = false;
        self.document_drag_task = None;
        for session in self.sessions.values() {
            session.document.selection.borrow_mut().dragging = false;
        }
        let applied = self.settings.applied.clone();
        self.settings_draft(&applied, window, cx);
        self.settings.open = true;
        self.toolbar_menu_open = false;
        self.settings
            .family
            .read(cx)
            .focus_handle(cx)
            .focus(window, cx);
        cx.notify();
    }
    pub(super) fn close_terminal_settings(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        // Cancel/Escape discards the unsaved draft only. Never write JSON and
        // never apply typography/cursor/scrollback. 143828 desktop Cancel failed
        // this contract (draft was written and the live cursor changed).
        let applied = self.settings.applied.clone();
        self.settings_draft(&applied, window, cx);
        self.settings.error = None;
        self.terminal.update(cx, |v, cx| {
            if v.cursor_style != applied.cursor_style || v.cursor_blink != applied.cursor_blink {
                v.set_cursor_prefs(applied.cursor_style, applied.cursor_blink, cx);
            }
            v.set_copy_on_select(applied.copy_on_select);
        });
        for session in self.sessions.values_mut() {
            if session.vt.history_limit() != applied.scrollback_lines as usize {
                session.vt.set_history_limit(applied.scrollback_lines as usize);
            }
        }
        self.settings.open = false;
        self.restore_terminal_key_focus(window, cx);
        cx.notify();
    }
    fn reset_terminal_settings_draft(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let mut default = TerminalSettings::default();
        // An env override makes scope read-only; resetting fonts cannot imply it
        // also changed an overridden persisted scope.
        if self.settings.env.is_some() {
            default.completion_root = self.settings.applied.completion_root.clone();
        }
        self.settings_draft(&default, window, cx);
        self.settings.error = None;
        cx.notify();
    }
    pub(super) fn save_terminal_settings(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let result = (|| {
            let family = self.settings.family.read(cx).value().trim().to_owned();
            let size = self
                .settings
                .size
                .read(cx)
                .value()
                .parse::<f32>()
                .map_err(|_| "字号不是有效数字".to_owned())?;
            let line = self
                .settings
                .line
                .read(cx)
                .value()
                .parse::<f32>()
                .map_err(|_| "行高不是有效数字".to_owned())?;
            let scope = if self.settings.env.is_some() {
                self.settings.applied.completion_root.clone()
            } else {
                store::canonical_root(&self.settings.root.read(cx).value())?
            };
            let next = TerminalSettings {
                font_family: family,
                font_size: size,
                line_height: line,
                completion_root: scope,
                cursor_style: self.settings.cursor_style,
                cursor_blink: self.settings.cursor_blink,
                scrollback_lines: self.settings.scrollback_lines,
                copy_on_select: self.settings.copy_on_select,
                history_persist: self.settings.history_persist,
            };
            next.validate()?;
            let typography = TerminalTypography::resolve(&next, cx, true)?;
            let effective = store::effective_scope(
                next.completion_root.as_deref(),
                self.settings.env.as_deref(),
            );
            store::save(&self.data_root, &next)?;
            Ok::<_, String>((next, typography, effective))
        })();
        let (next, typography, effective) = match result {
            Ok(v) => v,
            Err(e) => {
                self.settings.error = Some(e);
                cx.notify();
                return;
            }
        };
        self.dismiss_completion();
        self.completion.scope = effective.as_ref().ok().cloned().flatten();
        self.settings.applied = next;
        self.settings.error = effective.err();
        self.typography = typography.clone();
        self.document_drag_task = None;
        for session in self.sessions.values_mut() {
            let mut s = session.document.selection.borrow_mut();
            s.clear();
            s.geometry.clear();
            drop(s);
            session
                .vt
                .set_history_limit(self.settings.applied.scrollback_lines as usize);
            session
                .document
                .reanchor(&session.vt.document_snapshot());
        }
        self.terminal.update(cx, |v, cx| {
            v.set_typography(typography, cx);
            v.set_cursor_prefs(
                self.settings.applied.cursor_style,
                self.settings.applied.cursor_blink,
                cx,
            );
            v.set_copy_on_select(self.settings.applied.copy_on_select);
        });
        self.settings.open = false;
        self.restore_terminal_key_focus(window, cx);
        self.status = if self.settings.env.is_some() {
            if self.settings.error.is_some() {
                "终端字体、光标与回滚已保存；环境覆盖无效，本地路径补全仍禁用（详见终端设置）。"
            } else {
                "终端字体、光标与回滚已保存；补全范围由环境变量优先覆盖，本页未更改范围。"
            }
        } else {
            "终端字体、光标、回滚与本地补全范围已保存；实际字形、光标、选区和PTY viewport同步。"
        }
        .into();
        cx.notify();
    }
    /// 外观区：即时生效并持久化，不参与下方终端草稿的“取消即回滚”。
    fn render_appearance_section(&self, cx: &mut Context<Self>) -> AnyElement {
        let current = self.appearance;
        let mut section = div()
            .flex()
            .flex_col()
            .gap(px(6.))
            .pb(px(8.))
            .border_b_1()
            .border_color(theme::border())
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(6.))
                    .child(div().text_size(px(12.)).child("外观"))
                    .child(
                        div()
                            .text_size(px(10.5))
                            .text_color(theme::meta())
                            .child("切换即时生效并保存"),
                    ),
            );

        let mut theme_row = div().flex().items_center().gap(px(6.));
        theme_row = theme_row.child(div().w(px(64.)).text_size(px(11.5)).child("主题"));
        for (id, label, value) in [
            ("appearance-theme-light", "浅色", theme::ThemeVariant::Light),
            ("appearance-theme-dark", "深色", theme::ThemeVariant::Dark),
        ] {
            let mut next = current;
            next.theme = value;
            theme_row = theme_row.child(
                action_button(id, label, current.theme == value, cx)
                    .debug_selector(move || id.into())
                    .on_click(cx.listener(move |app, _, _, cx| {
                        app.apply_appearance(next, cx);
                    })),
            );
        }
        section = section.child(theme_row);

        let mut material_row = div().flex().items_center().gap(px(6.));
        material_row = material_row.child(div().w(px(64.)).text_size(px(11.5)).child("窗口材质"));
        for (id, label, value) in [
            ("appearance-material-acrylic", "亚克力", theme::MaterialMode::Acrylic),
            ("appearance-material-opaque", "标准", theme::MaterialMode::Opaque),
        ] {
            let mut next = current;
            next.material = value;
            material_row = material_row.child(
                action_button(id, label, current.material == value, cx)
                    .debug_selector(move || id.into())
                    .on_click(cx.listener(move |app, _, _, cx| {
                        app.apply_appearance(next, cx);
                    })),
            );
        }
        material_row = material_row.child(
            div()
                .text_size(px(10.))
                .text_color(theme::meta())
                .child("系统不支持时自动回退标准外观"),
        );
        section = section.child(material_row);

        let mut intensity_row = div().flex().items_center().gap(px(6.));
        intensity_row = intensity_row.child(div().w(px(64.)).text_size(px(11.5)).child("亚克力强度"));
        for (id, label, value) in [
            ("appearance-acrylic-clear", "清透", theme::AcrylicIntensity::Clear),
            ("appearance-acrylic-standard", "标准", theme::AcrylicIntensity::Standard),
            ("appearance-acrylic-deep", "沉稳", theme::AcrylicIntensity::Deep),
        ] {
            let mut next = current;
            next.intensity = value;
            intensity_row = intensity_row.child(
                action_button(id, label, current.intensity == value, cx)
                    .debug_selector(move || id.into())
                    .on_click(cx.listener(move |app, _, _, cx| {
                        app.apply_appearance(next, cx);
                    })),
            );
        }
        section = section.child(intensity_row);
        section.into_any_element()
    }

    pub(super) fn render_terminal_settings(&self, cx: &mut Context<Self>) -> AnyElement {
        let mut body = div()
            .id("terminal-settings-panel")
            .debug_selector(|| "terminal-settings-panel".into())
            .w(px(570.))
            .max_w(relative(0.96))
            .max_h(relative(0.94))
            .overflow_y_scroll()
            .p(px(16.))
            .rounded_md()
            .bg(theme::surface())
            .border_1()
            .border_color(theme::border())
            .flex()
            .flex_col()
            .gap(px(8.))
            .child(div().text_size(px(16.)).child("终端设置  Ctrl+,"))
            .child(div().text_size(px(11.)).child(
                "仅本机native设置；保存才应用，取消不改。不会读取生产配置、dotfiles或keyring。",
            ));
        body = body.child(self.render_appearance_section(cx));
        for (selector, label, input) in [
            (
                "settings-font-family",
                "字体 family（已安装等宽字体）",
                &self.settings.family,
            ),
            (
                "settings-font-size",
                "字号：11 / 12 / 13 / 14 / 15 / 16 / 18",
                &self.settings.size,
            ),
            (
                "settings-line-height",
                "行高倍率1.2–1.8（旧版预设1.2 / 1.4 / 1.6 / 1.8）",
                &self.settings.line,
            ),
        ] {
            body = body.child(div().text_size(px(12.)).child(label)).child(
                div()
                    .id(selector)
                    .debug_selector(move || selector.into())
                    .child(Input::new(input)),
            );
        }
        let fonts = if self.settings.fonts.is_empty() {
            "未枚举到已安装等宽候选，可手填已安装字体名".into()
        } else {
            format!("已安装候选：{}", self.settings.fonts.join("、"))
        };
        body = body
            .child(div().text_size(px(11.)).truncate().child(fonts))
            .child(div().text_size(px(11.)).child(format!(
                "当前有效：{} {}px，格子 {:.3}×{:.3}px（原生兼容默认DejaVu 12px/17px）",
                self.typography.family,
                self.typography.size,
                self.typography.cell_width,
                self.typography.cell_height
            )))
            .child(div().text_size(px(12.)).mt(px(4.)).child("光标样式"))
            .child(self.render_settings_choice_row(
                CursorStyle::ALL.map(|style| {
                    (
                        format!("settings-cursor-{}", style.as_key()),
                        style.as_label().to_string(),
                        self.settings.cursor_style == style,
                        style,
                    )
                }),
                cx,
                |app, style, _, cx| {
                    app.settings.cursor_style = style;
                    app.settings.error = None;
                    cx.notify();
                },
            ))
            .child(div().text_size(px(12.)).child("光标闪烁"))
            .child(self.render_settings_bool_row(cx))
            .child(div().text_size(px(12.)).child("回滚行数"))
            .child(self.render_settings_scrollback_row(cx))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .mt(px(4.))
                    .child(div().text_size(px(12.)).child("选中即复制"))
                    .child(self.render_settings_copy_on_select_row(cx))
                    .child(div().text_size(px(12.)).child("保存终端历史"))
                    .child(self.render_settings_history_persist_row(cx)),
            )
            .child(div().text_size(px(11.)).child("选中即复制默认关。关闭历史后不再写入，已有记录仍保留。"))
            .child(div().text_size(px(12.)).mt(px(4.)).child("本地补全根：绝对已存在目录；留空禁用"))
            .child(
                div()
                    .id("settings-completion-root")
                    .debug_selector(|| "settings-completion-root".into())
                    .child(Input::new(&self.settings.root).disabled(self.settings.env.is_some())),
            )
            .child(div().text_size(px(11.)).child(
                "仅真实cwd在canonical根内时列目录metadata，不读文件、不递归；范围外拒绝。不会自动cd或选HOME/全仓。SSH/SFTP仍unsupported。",
            ));
        if let Some(env) = &self.settings.env {
            body = body.child(div().text_size(px(11.)).text_color(theme::warn()).child(format!(
                "环境变量优先：{env}。root在本页只读；移除该变量并重启后可编辑。字体和光标仍可保存；无效覆盖值会禁用，不回落UI范围。"
            )));
        }
        if let Some(error) = &self.settings.error {
            body = body.child(
                div()
                    .text_size(px(12.))
                    .text_color(theme::danger())
                    .child(error.clone()),
            );
        }
        body = body
            .child(
                div()
                    .flex()
                    .gap(px(8.))
                    .child(
                        action_button("settings-reset", "重置本页草稿", false, cx)
                            .debug_selector(|| "settings-reset".into())
                            .on_click(cx.listener(|a, _, w, cx| a.reset_terminal_settings_draft(w, cx))),
                    )
                    .child(
                        action_button("settings-cancel", "取消", false, cx)
                            .debug_selector(|| "settings-cancel".into())
                            .on_mouse_down(MouseButton::Left, cx.listener(|a, _, w, cx| {
                                cx.stop_propagation();
                                a.close_terminal_settings(w, cx);
                            }))
                            .on_click(cx.listener(|a, _, w, cx| {
                                cx.stop_propagation();
                                if a.settings.open {
                                    a.close_terminal_settings(w, cx);
                                }
                            })),
                    )
                    .child(
                        action_button("settings-save", "保存并应用", true, cx)
                            .debug_selector(|| "settings-save".into())
                            .on_click(cx.listener(|a, _, w, cx| {
                                cx.stop_propagation();
                                a.save_terminal_settings(w, cx);
                            })),
                    ),
            )
            .child(div().text_size(px(10.)).child(
                "重置只改本页字体、光标、回滚及UI补全根草稿；仍须保存。不重置历史、连接、AI或系统设置。",
            ));
        div()
            .absolute()
            .inset_0()
            .bg(theme::scrim())
            .flex()
            .items_center()
            .justify_center()
            .child(body)
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .into_any_element()
    }

    fn render_settings_choice_row(
        &self,
        items: [(String, String, bool, CursorStyle); 3],
        cx: &mut Context<Self>,
        on_pick: fn(&mut Self, CursorStyle, &mut Window, &mut Context<Self>),
    ) -> AnyElement {
        let mut row = div().flex().gap(px(6.));
        for (id, label, on, style) in items {
            let selector = id.clone();
            row = row.child(
                div()
                    .id(SharedString::from(id.clone()))
                    .debug_selector(move || selector.clone().into())
                    .px(px(10.))
                    .py(px(4.))
                    .rounded_md()
                    .text_size(px(12.))
                    .when(on, |d| d.bg(theme::accent()).text_color(rgb(0xffffff)))
                    .when(!on, |d| {
                        d.bg(theme::surface())
                            .border_1()
                            .border_color(theme::border())
                    })
                    .child(label)
                    .on_click(cx.listener(move |a, _, w, cx| on_pick(a, style, w, cx))),
            );
        }
        row.into_any_element()
    }

    fn render_settings_bool_row(&self, cx: &mut Context<Self>) -> AnyElement {
        let mut row = div().flex().gap(px(6.));
        for (id, label, on, value) in [
            ("settings-cursor-blink-on", "开", self.settings.cursor_blink, true),
            ("settings-cursor-blink-off", "关", !self.settings.cursor_blink, false),
        ] {
            row = row.child(
                div()
                    .id(id)
                    .debug_selector(move || id.into())
                    .px(px(10.))
                    .py(px(4.))
                    .rounded_md()
                    .text_size(px(12.))
                    .when(on, |d| d.bg(theme::accent()).text_color(rgb(0xffffff)))
                    .when(!on, |d| {
                        d.bg(theme::surface())
                            .border_1()
                            .border_color(theme::border())
                    })
                    .child(label)
                    .on_click(cx.listener(move |a, _, _, cx| {
                        a.settings.cursor_blink = value;
                        a.settings.error = None;
                        cx.notify();
                    })),
            );
        }
        row.into_any_element()
    }

    fn render_settings_scrollback_row(&self, cx: &mut Context<Self>) -> AnyElement {
        let mut row = div().flex().gap(px(6.));
        for n in SCROLLBACK_OPTIONS {
            let id = format!("settings-scrollback-{n}");
            let on = self.settings.scrollback_lines == n;
            let selector = id.clone();
            row = row.child(
                div()
                    .id(SharedString::from(id.clone()))
                    .debug_selector(move || selector.clone().into())
                    .px(px(10.))
                    .py(px(4.))
                    .rounded_md()
                    .text_size(px(12.))
                    .when(on, |d| d.bg(theme::accent()).text_color(rgb(0xffffff)))
                    .when(!on, |d| {
                        d.bg(theme::surface())
                            .border_1()
                            .border_color(theme::border())
                    })
                    .child(n.to_string())
                    .on_click(cx.listener(move |a, _, _, cx| {
                        a.settings.scrollback_lines = n;
                        a.settings.error = None;
                        cx.notify();
                    })),
            );
        }
        row.into_any_element()
    }

    fn render_settings_copy_on_select_row(&self, cx: &mut Context<Self>) -> AnyElement {
        let mut row = div().flex().gap(px(6.));
        for (id, label, on, value) in [
            ("settings-copy-on-select-on", "开", self.settings.copy_on_select, true),
            ("settings-copy-on-select-off", "关", !self.settings.copy_on_select, false),
        ] {
            row = row.child(
                div()
                    .id(id)
                    .debug_selector(move || id.into())
                    .px(px(10.))
                    .py(px(4.))
                    .rounded_md()
                    .text_size(px(12.))
                    .when(on, |d| d.bg(theme::accent()).text_color(rgb(0xffffff)))
                    .when(!on, |d| {
                        d.bg(theme::surface())
                            .border_1()
                            .border_color(theme::border())
                    })
                    .child(label)
                    .on_click(cx.listener(move |a, _, _, cx| {
                        a.settings.copy_on_select = value;
                        a.settings.error = None;
                        cx.notify();
                    })),
            );
        }
        row.into_any_element()
    }

    fn render_settings_history_persist_row(&self, cx: &mut Context<Self>) -> AnyElement {
        let mut row = div().flex().gap(px(6.));
        for (id, label, on, value) in [
            ("settings-history-persist-on", "开", self.settings.history_persist, true),
            ("settings-history-persist-off", "关", !self.settings.history_persist, false),
        ] {
            row = row.child(
                div()
                    .id(id)
                    .debug_selector(move || id.into())
                    .px(px(10.))
                    .py(px(4.))
                    .rounded_md()
                    .text_size(px(12.))
                    .when(on, |d| d.bg(theme::accent()).text_color(rgb(0xffffff)))
                    .when(!on, |d| {
                        d.bg(theme::surface())
                            .border_1()
                            .border_color(theme::border())
                    })
                    .child(label)
                    .on_click(cx.listener(move |a, _, _, cx| {
                        a.settings.history_persist = value;
                        a.settings.error = None;
                        cx.notify();
                    })),
            );
        }
        row.into_any_element()
    }
}
