//! 终端模块元数据描述。

use omnipanel_app_core::{ModuleCategory, ModuleDescriptor};

pub const TERMINAL_MODULE_ID: &str = "terminal";

/// 终端模块在应用模块注册表中的描述。
pub fn descriptor() -> ModuleDescriptor {
    ModuleDescriptor::new(
        TERMINAL_MODULE_ID,
        "终端",
        "terminal",
        ModuleCategory::Core,
        10,
    )
    .with_description("本地 PTY / SSH 会话、命令栏与 AI 审批卡片")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn terminal_descriptor_is_stable() {
        let d = descriptor();
        assert_eq!(d.id, "terminal");
        assert_eq!(d.title, "终端");
        assert_eq!(d.icon, "terminal");
        assert_eq!(d.category, ModuleCategory::Core);
        assert_eq!(d.order, 10);
        assert!(!d.description.is_empty());
    }
}