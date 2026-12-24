# 共享 crate 去 UI 化审计（P0-3）

> 生成于 2026-12-17（P0 阶段）。扫描范围：`crates/*/Cargo.toml` 与 `crates/**/*.rs`。

## 结论

1. **`crates/*` 中没有任何 crate 依赖 `tauri`**（Cargo.toml 无 tauri 依赖项，Rust 源码仅 1 处注释提及）。
   原生端可以直接 path 共享这些 crate，不需要先解耦事件出口。
2. **无任何共享 crate 引用 `gpui`**（反向约束成立）。
3. **20 个共享 crate 依赖 `specta`**（`=2.0.0-rc.25`，仅 derive 宏 + 类型定义，不依赖 tauri）。
   对 native 无编译/运行问题，列为后续可选清理项（feature-gate 掉可减少 native 的依赖面与编译时间）。
4. `omnipanel-transfer` 的 `specta` 已是 optional feature；`omnipanel-server` 的 `EventBus` 模式可作为后续
   `omnipanel-app-core` 事件总线的参考实现。

## 含 tauri 字样的位置与判定

| 位置 | 内容 | 判定 |
|---|---|---|
| `crates/omnipanel-panel/Cargo.toml` | description 文案「从 src-tauri 与 omnipanel-server 下沉复用」 | 仅文案，无依赖 |
| `crates/omnipanel-s3/Cargo.toml` | description 文案「从桌面端 src-tauri 下沉复用」 | 仅文案，无依赖 |
| `crates/omnipanel-server/Cargo.toml` | description 文案「与 Tauri 桌面端共用同一套 Rust 业务能力」 | 仅文案，无依赖 |
| `crates/omnipanel-transfer/Cargo.toml` | description 文案「无 Tauri 依赖」 | 仅文案，无依赖 |
| `crates/omnipanel-server/src/state.rs:3` | 文档注释「Web 端……无法使用桌面端依赖 `tauri::AppHandle` 的 `AppState`」 | 仅注释，无依赖 |
| `native/crates/omnipanel-app-services/src/ai/orchestrator.rs:6`、`local_pty_core/mod.rs:393` | native 侧注释提及 tauri | 仅注释，无依赖 |

## 依赖 specta 的共享 crate（20 个）

`omnipanel-assistant`、`-bg`、`-cloud-aliyun`、`-core`、`-db`、`-db-sync`、`-docker`、`-error`、`-exec`、
`-knowledge-source`、`-mcp`、`-panel`、`-plugin`、`-presence`、`-protocol`、`-server`、`-ssh`、`-store`、
`-transfer`（optional feature `specta`）、以及 `omnipanel-store` 额外依赖 `specta-typescript`。

- 影响：native 编译会额外编译 `specta` 及其派生宏（纯 Rust proc-macro），无运行时成本。
- 后续：可在 P1/P2 逐一评估把 `specta` 改为 optional feature（`#[cfg_attr(feature = "specta", derive(specta::Type))]`），
  降低 native 依赖面；不改也能正常工作，不阻塞迁移。

## P0 已完成的拷贝替换（4 个）

| 原 MVP 拷贝 crate | 状态 | 替换为 | 适配说明 |
|---|---|---|---|
| `omnipanel-error`（203 行） | 已删除 | `crates/omnipanel-error` | 原拷贝与共享版源码逐字节一致，改依赖路径即可 |
| `omnipanel-ssh`（9,976 行） | 已删除 | `crates/omnipanel-ssh` | 共享版更新（key attempt scope、openssh_config 扩展等）；把 native 独有的**主机公钥 SHA256 pin**（`connect_verified` / `probe_host_key` / `interactive_client_config`）反向移植进共享 crate，默认 `connect()` 行为不变 |
| `omnipanel-ai-core`（1,972 行，0.8.58 抽取） | 已删除 | `crates/omnipanel-ai` | 编排器/类型/Provider trait 同构；`OpenAiProvider` 改走 `providers::openai`；SSE 解析改用共享 `providers::openai::parse_sse_line` |
| `omnipanel-db-sqlite`（1,055 行，0.8.58 抽取） | 已删除 | `crates/omnipanel-db`（`default-features=false, features=["sqlite"]`） | 共享 crate 增加 `#[cfg(feature = "sqlite")] pub use sqlite::SqliteDriver;` 导出；`DbDriver`/`DbParams`/`QueryResult`/`wrap_select_with_limit` 同名同签名 |

## 遗留观察

- `omnipanel-db` 在仅启用 `sqlite` feature 时有 5 个 dead-code / unused-import warning（`json_value` 系列），
  是 feature 子集导致的既有情况，不影响 native；后续可加 `#[cfg(feature = "host")]` 收口。
- `omnipanel-ssh` 的主机指纹校验目前只有 native 生产入口使用 `connect_verified`；Tauri 端是否接入由后续单独排期。