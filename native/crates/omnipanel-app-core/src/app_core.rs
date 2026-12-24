//! `AppCore`：无 UI 依赖的应用核心容器。
//!
//! 架构文档 §4 中 `app-core` 的职责（services / sessions / events / tasks /
//! settings / commands / types）在这里有一个稳定的聚合入口：
//! - [`NativePaths`]：数据目录（沿用 `~/.omnipd-native` 与隔离覆盖）；
//! - [`EventBus`]：结构化 [`crate::events::AppEvent`] 分发；
//! - [`CommandRegistry`]：命令面板数据源；
//! - [`ModuleRegistry`]：内置模块元数据；
//! - [`DeliveryGate`]：按标签页隔离的后台任务生命周期（迟到事件丢弃）。
//!
//! 后续把终端 / 数据库会话 actor 收进来时，UI 只依赖本类型暴露的方法。

use crate::commands::{CommandEntry, CommandRegistry};
use crate::events::EventBus;
use crate::modules::ModuleRegistry;
use crate::paths::NativePaths;
use crate::task::DeliveryGate;

pub struct AppCore {
    pub paths: NativePaths,
    pub events: EventBus,
    pub commands: CommandRegistry,
    pub modules: ModuleRegistry,
    pub tasks: DeliveryGate,
}

impl AppCore {
    /// 构造核心容器（不触碰磁盘，便于单测）。
    pub fn new(paths: NativePaths) -> Self {
        Self {
            paths,
            events: EventBus::default(),
            commands: CommandRegistry::new(),
            modules: ModuleRegistry::new(),
            tasks: DeliveryGate::new(),
        }
    }

    /// 确保数据目录存在后构造核心容器。
    pub fn open(paths: NativePaths) -> anyhow::Result<Self> {
        paths.ensure()?;
        Ok(Self::new(paths))
    }

    /// 注册 shell 内置命令（命令面板的初始数据源）。
    pub fn register_builtin_commands(&mut self) {
        let builtins = [
            CommandEntry::new("terminal.open_local", "新建本地终端", "终端")
                .keyword("terminal")
                .keyword("local")
                .keyword("pty"),
            CommandEntry::new("terminal.open_ssh", "新建 SSH 连接", "终端").keyword("ssh"),
            CommandEntry::new("database.refresh", "刷新数据库表", "数据库").keyword("database"),
        ];
        for entry in builtins {
            self.commands.register(entry);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::events::{AppEventKind, EventTopic};
    use crate::modules::{ModuleCategory, ModuleDescriptor};

    #[tokio::test]
    async fn core_wires_events_commands_modules_tasks_headlessly() {
        let dir = tempfile::tempdir().unwrap();
        let core = AppCore::open(NativePaths::new(dir.path().join("native-home"))).unwrap();
        assert!(core.paths.root.is_dir());

        let mut subscription = core.events.subscribe().on_topic(EventTopic::Workspace);
        let published = core.events.publish(AppEventKind::WorkspaceChanged);
        let received = subscription.recv().await.unwrap();
        assert_eq!(received, published);

        let mut core = core;
        core.register_builtin_commands();
        assert_eq!(core.commands.search("本地", 5)[0].entry.id, "terminal.open_local");

        assert!(core.modules.register(ModuleDescriptor::new(
            "terminal",
            "终端",
            "terminal",
            ModuleCategory::Core,
            10
        )));
        assert_eq!(core.modules.title("terminal"), Some("终端"));

        let task = core.tasks.begin("tab-1", crate::TaskKind::AiStream);
        assert!(core.tasks.is_current("tab-1", task.id));
        core.tasks.close_tab("tab-1");
        assert!(!core.tasks.is_current("tab-1", task.id));
    }
}