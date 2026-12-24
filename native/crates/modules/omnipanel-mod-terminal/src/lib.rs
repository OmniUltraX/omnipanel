//! 终端模块 crate（`omnipanel-mod-terminal`）。
//!
//! 依赖约束：只依赖 `omnipanel-app-core`（领域类型/服务）与 `omnipanel-ui`
//! （设计系统），不直接依赖 `crates/omnipanel-ssh` 等共享领域 crate。
//!
//! P1 迁移范围：
//! - [`descriptor`]：模块元数据，供 `omnipanel-native` 的模块注册表使用；
//! - [`presentation`]：无 GPUI 依赖的展示投影（输出预览、执行结果摘要）；
//! - [`workspace_status`]：状态栏纯函数；
//! - [`typography`]：终端排版测量（依赖 `gpui-kit` 与设置模型）；
//! - [`view`]：`TerminalView` 实体（自绘终端、选择/复制/搜索高亮/尺寸测量）；
//! - [`document`]：`TerminalDocument` 历史块与实时块重排；
//! - [`selection`]：跨块文档选区与拖拽几何；
//! - [`keys`]：终端按键到 PTY 字节的编码；
//! - [`session`]：单标签终端会话状态（`TerminalSession`，含 VT/PTY/SSH 句柄与 AI 状态）；
//! - [`controls`]：终端交互按钮与 AI 时间线卡片控件；
//! - [`toolbar`]：终端工具栏与本地状态模型。
//!
//! 会话策略（连接/审批/标签切换）仍在可执行壳与 `app-core` 服务层；P2 继续
//! 把会话 actor 与壳内编排下沉到 `app-core`。

pub mod controls;
pub mod descriptor;
pub mod document;
pub mod keys;
pub mod presentation;
pub mod selection;
pub mod session;
pub mod toolbar;
pub mod typography;
pub mod view;
pub mod workspace_status;

pub use descriptor::{TERMINAL_MODULE_ID, descriptor};