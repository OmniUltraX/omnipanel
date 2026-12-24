//! 内置模块注册表（P1：元数据统一入口；`open` 渲染入口在 P2 继续抽象）。
//!
//! 独立模块 crate 各自导出 [`ModuleDescriptor`]，这里按 `order` 汇总；
//! 侧栏、顶栏标题与后续命令面板共用同一份数据，避免字符串散落在 UI 代码里。

use std::sync::OnceLock;

use omnipanel_app_core::{ModuleCategory, ModuleDescriptor, ModuleRegistry};

/// 数据库模块的临时描述（P2 拆出 `omnipanel-mod-database` 后迁走）。
pub const DATABASE_MODULE_ID: &str = "database";

pub fn builtin_registry() -> ModuleRegistry {
    let mut registry = ModuleRegistry::new();
    registry.register(omnipanel_mod_terminal::descriptor());
    registry.register(
        ModuleDescriptor::new(
            DATABASE_MODULE_ID,
            "数据库",
            "database",
            ModuleCategory::Core,
            20,
        )
        .with_description("SQLite 表浏览与只读查询"),
    );
    registry
}

static BUILTIN: OnceLock<ModuleRegistry> = OnceLock::new();

/// 进程内共享的内置模块注册表。
pub fn builtin() -> &'static ModuleRegistry {
    BUILTIN.get_or_init(builtin_registry)
}

/// 按模块 id 取标题；未注册时返回 `fallback`。
pub fn title_or(id: &str, fallback: &'static str) -> &'static str {
    builtin().title(id).unwrap_or(fallback)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builtin_modules_are_registered_in_order() {
        let registry = builtin();
        let ids: Vec<&str> = registry.ordered().iter().map(|m| m.id).collect();
        assert_eq!(ids, ["terminal", "database"]);
        assert_eq!(title_or("terminal", "?"), "终端");
        assert_eq!(title_or("database", "?"), "数据库");
        assert_eq!(title_or("missing", "回退"), "回退");
    }
}