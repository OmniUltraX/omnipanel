//! 编译期内置模块注册表（无 UI 依赖的元数据层）。
//!
//! 独立模块 crate（`native/crates/modules/omnipanel-mod-*`）各自导出一个
//! [`ModuleDescriptor`]，可执行壳在启动时把它们注册进 [`ModuleRegistry`]。
//! `open` 渲染入口在 P2 继续抽象，本层先把 id / 标题 / 图标键 / 排序稳定下来，
//! 供侧栏、命令面板与设置页共用同一份数据。

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum ModuleCategory {
    Core,
    Tool,
    Cloud,
    Plugin,
}

impl ModuleCategory {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Core => "core",
            Self::Tool => "tool",
            Self::Cloud => "cloud",
            Self::Plugin => "plugin",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModuleDescriptor {
    /// 稳定标识，例如 `"terminal"`、`"database"`。
    pub id: &'static str,
    /// 界面展示标题（v1 直接为中文，后续接 i18n key）。
    pub title: &'static str,
    /// 语义图标键，由 `omnipanel-ui::icons` 解析为具体图形。
    pub icon: &'static str,
    pub category: ModuleCategory,
    /// 侧栏排序权重（越小越靠前）。
    pub order: u32,
    pub description: &'static str,
}

impl ModuleDescriptor {
    pub fn new(
        id: &'static str,
        title: &'static str,
        icon: &'static str,
        category: ModuleCategory,
        order: u32,
    ) -> Self {
        Self {
            id,
            title,
            icon,
            category,
            order,
            description: "",
        }
    }

    pub fn with_description(mut self, description: &'static str) -> Self {
        self.description = description;
        self
    }
}

#[derive(Debug, Default, Clone)]
pub struct ModuleRegistry {
    modules: Vec<ModuleDescriptor>,
}

impl ModuleRegistry {
    pub fn new() -> Self {
        Self::default()
    }

    /// 注册模块；重复 `id` 返回 `false` 且保留先注册者。
    pub fn register(&mut self, descriptor: ModuleDescriptor) -> bool {
        if self.modules.iter().any(|m| m.id == descriptor.id) {
            return false;
        }
        self.modules.push(descriptor);
        true
    }

    /// 按 `order` 再按 `id` 排序后的全部模块。
    pub fn ordered(&self) -> Vec<&ModuleDescriptor> {
        let mut all: Vec<&ModuleDescriptor> = self.modules.iter().collect();
        all.sort_by(|a, b| a.order.cmp(&b.order).then_with(|| a.id.cmp(b.id)));
        all
    }

    pub fn get(&self, id: &str) -> Option<&ModuleDescriptor> {
        self.modules.iter().find(|m| m.id == id)
    }

    pub fn title(&self, id: &str) -> Option<&'static str> {
        self.get(id).map(|m| m.title)
    }

    pub fn by_category(&self, category: ModuleCategory) -> Vec<&ModuleDescriptor> {
        self.ordered()
            .into_iter()
            .filter(|m| m.category == category)
            .collect()
    }

    pub fn len(&self) -> usize {
        self.modules.len()
    }

    pub fn is_empty(&self) -> bool {
        self.modules.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn duplicate_ids_rejected_and_order_is_stable() {
        let mut registry = ModuleRegistry::new();
        assert!(registry.register(ModuleDescriptor::new(
            "terminal",
            "终端",
            "terminal",
            ModuleCategory::Core,
            20
        )));
        assert!(registry.register(ModuleDescriptor::new(
            "database",
            "数据库",
            "database",
            ModuleCategory::Core,
            10
        )));
        assert!(!registry.register(ModuleDescriptor::new(
            "terminal",
            "重复",
            "terminal",
            ModuleCategory::Core,
            1
        )));
        let ids: Vec<&str> = registry.ordered().iter().map(|m| m.id).collect();
        assert_eq!(ids, ["database", "terminal"]);
        assert_eq!(registry.title("terminal"), Some("终端"));
        assert_eq!(registry.by_category(ModuleCategory::Tool).len(), 0);
        assert_eq!(registry.by_category(ModuleCategory::Core).len(), 2);
    }
}