//! Explicit normal UI; no model-list probe, external request or credential import.
use super::NativeApp;
use crate::{terminal_controls::action_button, theme};
use gpui_kit::{
    component::input::{Input, InputState},
    prelude::*,
    *,
};
use omnipanel_app_core::ai::configured::ProviderConfig;
pub(super) struct ProviderUiState {
    pub open: bool,
    pub applied: ProviderConfig,
    pub credential: Option<String>,
    pub provider: Entity<InputState>,
    pub endpoint: Entity<InputState>,
    pub model: Entity<InputState>,
    pub timeout: Entity<InputState>,
    pub key: Entity<InputState>,
    pub clear_key: bool,
    pub error: Option<String>,
}
fn blank_key(w: &mut Window, cx: &mut Context<NativeApp>) -> Entity<InputState> {
    cx.new(|cx| {
        let mut i = InputState::new(w, cx);
        i.set_masked(true, w, cx);
        i
    })
}
impl ProviderUiState {
    pub fn new(root: &std::path::Path, w: &mut Window, cx: &mut Context<NativeApp>) -> Self {
        let (applied, error) = match ProviderConfig::load(root) {
            Ok(c) => (c, None),
            Err(e) => (ProviderConfig::default(), Some(e)),
        };
        Self {
            open: false,
            applied,
            credential: None,
            provider: cx.new(|cx| InputState::new(w, cx)),
            endpoint: cx.new(|cx| InputState::new(w, cx)),
            model: cx.new(|cx| InputState::new(w, cx)),
            timeout: cx.new(|cx| InputState::new(w, cx)),
            key: blank_key(w, cx),
            clear_key: false,
            error,
        }
    }
}
impl NativeApp {
    pub(super) fn open_provider_settings(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        if self.settings.open
            || self.add_dialog_open
            || self.auth_dialog_tab.is_some()
            || self.hostkey_pending.is_some()
        {
            return;
        }
        self.dismiss_completion();
        self.search.open = false;
        self.history.open = false;
        self.toolbar_menu_open = false;
        for (i, value) in [
            (
                &self.provider_settings.provider,
                self.provider_settings.applied.provider.clone(),
            ),
            (
                &self.provider_settings.endpoint,
                self.provider_settings.applied.endpoint.clone(),
            ),
            (
                &self.provider_settings.model,
                self.provider_settings.applied.model.clone(),
            ),
            (
                &self.provider_settings.timeout,
                self.provider_settings.applied.timeout_seconds.to_string(),
            ),
        ] {
            i.update(cx, |i, cx| i.set_value(value, w, cx));
        }
        self.provider_settings.key = blank_key(w, cx);
        self.provider_settings.clear_key = false;
        self.provider_settings.open = true;
        self.provider_settings
            .provider
            .read(cx)
            .focus_handle(cx)
            .focus(w, cx);
        cx.notify();
    }
    pub(super) fn close_provider_settings(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        self.provider_settings.key = blank_key(w, cx);
        self.provider_settings.clear_key = false;
        self.provider_settings.open = false;
        self.restore_terminal_key_focus(w, cx);
        cx.notify();
    }
    fn save_provider_settings(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        let config = ProviderConfig {
            provider: self
                .provider_settings
                .provider
                .read(cx)
                .value()
                .trim()
                .into(),
            endpoint: self
                .provider_settings
                .endpoint
                .read(cx)
                .value()
                .trim()
                .trim_end_matches('/')
                .into(),
            model: self.provider_settings.model.read(cx).value().trim().into(),
            timeout_seconds: match self.provider_settings.timeout.read(cx).value().parse() {
                Ok(v) => v,
                Err(_) => {
                    self.provider_settings.error = Some("超时须为1–120整数秒".into());
                    cx.notify();
                    return;
                }
            },
        };
        let key = self.provider_settings.key.read(cx).value().to_string();
        let valid = (|| {
            config.validate()?;
            if key.len() >= 4 && (config.endpoint.contains(&key) || config.model.contains(&key)) {
                return Err("Key禁止放入非secret endpoint/model字段".into());
            }
            if key.chars().any(char::is_control) {
                return Err("Key不可含控制字符".into());
            }
            config.save(&self.data_root)
        })();
        if let Err(e) = valid {
            self.provider_settings.error = Some(e);
            cx.notify();
            return;
        }
        let ids: Vec<_> = self.sessions.keys().copied().collect();
        for id in ids {
            if self.sessions[&id].ai_cancel.is_some()
                && matches!(
                    self.sessions[&id].agent_phase,
                    omnipanel_app_core::ai::ShellAgentPhase::Streaming
                        | omnipanel_app_core::ai::ShellAgentPhase::Executing
                        | omnipanel_app_core::ai::ShellAgentPhase::AwaitingApproval
                )
            {
                self.cancel_ai(id, cx);
            }
        }
        if self.provider_settings.clear_key
            || config.endpoint != self.provider_settings.applied.endpoint
        {
            self.provider_settings.credential = None;
        }
        if !key.trim().is_empty() {
            self.provider_settings.credential = Some(key);
        }
        self.provider_settings.applied = config;
        self.provider_settings.error = None;
        self.ai_use_mock = false;
        self.status="Provider非secret配置已保存，未联网；key仅本进程内存，重启需重填。明确提交AI请求后才发送；逐tool仍须批准。".into();
        self.close_provider_settings(w, cx);
    }
    pub(super) fn render_provider_settings(&self, cx: &mut Context<Self>) -> AnyElement {
        let mut body=div().id("provider-settings-panel").debug_selector(||"provider-settings-panel".into()).w(px(580.)).max_w(relative(0.96)).max_h(relative(0.94)).overflow_y_scroll().p(px(16.)).rounded_md().bg(theme::surface_elevated()).border_1().border_color(theme::border()).flex().flex_col().gap(px(8.)).child(div().text_size(px(16.)).child("AI Provider配置 · 保存不联网"))
 .child(div().text_size(px(11.)).child("当前只接OpenAI-compatible真实HTTP/SSE client；其他provider/完整ShellAgent/Plan未齐。不自动读取keyring/生产配置，不自动获取模型列表。保存将停止未完成AI请求/未批准工具；不自动kill已批准的PTY命令。"));
        for (id, label, i) in [
            (
                "provider-kind",
                "Provider：openai-compatible（唯一已迁移选项）",
                &self.provider_settings.provider,
            ),
            (
                "provider-endpoint",
                "Endpoint base URL（非secret，远端须HTTPS）",
                &self.provider_settings.endpoint,
            ),
            (
                "provider-model",
                "Model：明确输入，非secret，无自动探测",
                &self.provider_settings.model,
            ),
            (
                "provider-timeout",
                "请求超时：1–120秒（含流式传输）",
                &self.provider_settings.timeout,
            ),
            (
                "provider-key",
                "API key（masked，仅内存；留空保留当前会话key）",
                &self.provider_settings.key,
            ),
        ] {
            body = body.child(div().text_size(px(12.)).child(label)).child(
                div()
                    .id(id)
                    .debug_selector(move || id.into())
                    .child(Input::new(i)),
            );
        }
        body=body.child(div().text_size(px(11.)).child(format!("当前key：{}。重启需重填；改Endpoint且未填新key时会清除旧key。",if self.provider_settings.credential.is_some(){"内存中已设置（不显示）"}else{"未设置"})))
 .child(div().text_size(px(11.)).child("本轮验收仅127.0.0.1隔离协议服务+public token/model，不是真实AI智力验收；默认远端地址只显示，不主动连接。"));
        if self.provider_settings.clear_key {
            body = body.child(
                div()
                    .text_color(theme::warn())
                    .child("保存后清除内存key；取消则保持原key。"),
            );
        }
        if let Some(e) = &self.provider_settings.error {
            body = body.child(div().text_color(theme::danger()).child(e.clone()));
        }
        body = body.child(
            div()
                .flex()
                .gap(px(8.))
                .child(
                    action_button("provider-clear-key", "清除key草稿", false, cx)
                        .debug_selector(|| "provider-clear-key".into())
                        .on_click(cx.listener(|a, _, w, cx| {
                            a.provider_settings.key = blank_key(w, cx);
                            a.provider_settings.clear_key = true;
                            cx.notify();
                        })),
                )
                .child(
                    action_button("provider-cancel", "取消", false, cx)
                        .debug_selector(|| "provider-cancel".into())
                        .on_click(cx.listener(|a, _, w, cx| a.close_provider_settings(w, cx))),
                )
                .child(
                    action_button("provider-save", "保存（不发请求）", true, cx)
                        .debug_selector(|| "provider-save".into())
                        .on_click(cx.listener(|a, _, w, cx| a.save_provider_settings(w, cx))),
                ),
        );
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
}
