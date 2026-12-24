//! 设计系统 v1：基础控件补齐（P1）——Tabs、Menu/Popover、Dialog、Toast、CommandPalette。

pub mod command_palette;
pub mod overlay;
pub mod tabs;

pub use command_palette::{
    CommandPaletteState, PaletteEntry, command_palette_overlay, score_entry,
};
pub use overlay::{
    DialogModel, MenuItem, MenuRow, MenuState, ToastEntry, ToastKind, ToastQueue,
    dialog_overlay, menu_panel, popover, toast_stack,
};
pub use tabs::{TabItem, clamp_selection, tabs};