//! 旧 `theme` 模块路径的兼容垫片：设计系统令牌已迁移至 `omnipanel-ui::tokens`。
//! 新代码请直接使用 `omnipanel_ui::tokens`，本文件只负责把现有 `crate::theme` 引用接住。

pub use omnipanel_ui::tokens::*;