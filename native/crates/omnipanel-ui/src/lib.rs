//! OmniPanel Native 设计系统 v1（`omnipanel-ui`）。
//!
//! 依赖方向约束（架构文档 §4）：本 crate 只依赖 `gpui-kit` / `gpui` 与 `tokio`，
//! **不得**依赖任何业务 crate（`omnipanel-app-core`、`crates/*`）或模块 crate。
//!
//! 当前导出：
//! - [`tokens`]：官方浅色主题令牌 + 结构化 [`tokens::Palette`]；
//! - [`icons`]：导航图标与产品标记；
//! - [`components`]：通用 chrome（导航按钮、侧栏条目、顶栏、标签栏、状态栏、空态…）；
//! - [`widgets`]：v1 基础控件（Badge、SectionLabel、Kbd、Divider 等）；
//! - [`bridge`]：`UiBridge` 按帧合并通知原语（Tokio → GPUI 主线程的唯一通道）。

pub mod bridge;
pub mod components;
pub mod controls;
pub mod icons;
pub mod tokens;
pub mod widgets;

pub use bridge::{BridgeStats, FrameCoalescer, UiBridge};
pub use components::*;
pub use controls::{
    CommandPaletteState, DialogModel, MenuItem, MenuRow, MenuState, PaletteEntry, TabItem,
    ToastEntry, ToastKind, ToastQueue, clamp_selection, command_palette_overlay, dialog_overlay,
    menu_panel, popover, score_entry, tabs, toast_stack,
};
pub use widgets::{badge, divider, kbd, section_label, BadgeTone};