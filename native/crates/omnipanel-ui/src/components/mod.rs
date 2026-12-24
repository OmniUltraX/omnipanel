//! 通用 chrome 组件（自 MVP 壳层抽出，唯一对外出口）。
//!
//! 保持纯展示、无会话策略：策略与状态都在 `omnipanel-app-core` 与各模块 crate。

mod chrome;
mod feedback;

pub use chrome::{
    dim_scrim, field_block, fixture_badge, fixture_identity, nav_button, rail_item,
    session_tree_item, status_bar, tab_bar_row, toolbar_chip, topbar,
};
pub use feedback::{empty_state, error_banner, loading_line};