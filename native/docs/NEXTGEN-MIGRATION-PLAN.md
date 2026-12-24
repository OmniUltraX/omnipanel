# OmniPanel 下一代迁移规划 v0.1

> 状态：草案（2026-12-17）｜配套：[NEXTGEN-ARCHITECTURE.md](./NEXTGEN-ARCHITECTURE.md)
> 总原则：**并行双轨、共享内核、垂直切片、每阶段可验收可叫停**。Tauri 版继续发版养用户，GPUI 版独立演进到达标再切换。

## 0. 路线总览

| 阶段 | 时间估算* | 主题 | 里程碑 |
|---|---|---|---|
| **P0** | 1–2 周 | 共享内核打通 + 仓库整合 + parity 工具 | 原生 exe 由共享 crate 构建，零本地拷贝 |
| **P1** | 2–3 周 | 架构骨架 + UI 设计系统 v0 + 5 个 spike | terminal 成为新架构参考模块；spike 有结论 |
| **P2** | 4–6 周 | 竖切一：日常自用 alpha（Tier 1） | go/no-go #1：本人日常自用 14 天 |
| **P3** | 8–12 周 | 模块扩展（Tier 2 → Tier 3） | go/no-go #2：全模块 parity 审计完成 |
| **P4** | 2–3 周 | 打包/更新/切换 | beta → 默认切换，Tauri 维护模式 |

\* 假设 1 名主力（你 + AI 助手）的节奏，不含 Tauri 维护占用；浮动 ±50% 属正常。

## 1. P0：共享内核打通（先做，1–2 周）

### P0-1 仓库拓扑落定（建议：并入原仓单 workspace）

- 在 `omnipanel/` 新建 `native/`，迁入 MVP 的 `omnipanel-native` 与 `omnipanel-app-services`、测试、脚本、docs（先不带 `target/`）。
- 根 `Cargo.toml`：`members` 增加 `native/omnipanel-native`；`[patch.crates-io]` 合并（原有 specta/ts_* 系列 + gpui 的 gpui、gpui-macros、gpui-pre-macros）。
- 好处：共享 crate 与两套 UI **原子提交、同一 lockfile、同一 CI**；避免独立仓 + path 依赖在共享 crate 改 API 时“一边绿一边挂”。
- 备选（若暂不动主仓）：MVP 仓用 `path = "../omnipanel/crates/..."` 直连，CI checkout 两个仓；缺点见上。**需在 P0 第一周拍板。**

### P0-2 四个拷贝 crate 换回共享源（删本地副本）

| MVP 副本（行数） | 替换为（原仓） | 处理要点 |
|---|---|---|
| `omnipanel-error`（203） | `crates/omnipanel-error` | 内容逐字节一致，改路径即可 |
| `omnipanel-ssh`（9,976） | `crates/omnipanel-ssh`（10,208） | 两边已漂移（`lib.rs` 不同），以原仓为准，适配 native 调用点，回归 tmux/会话测试 |
| `omnipanel-ai-core`（1,972） | `crates/omnipanel-ai`（3,723） | MVP 是 0.8.58 抽取子集；按需用原 crate 公开 API 重接 orchestrator/provider/sse，缺口回补到共享 crate |
| `omnipanel-db-sqlite`（1,055） | `crates/omnipanel-db` + `engine-*` | 引入 sqlx 体系（Postgres/MySQL/Redis 同时到位），SQLite 走同一 `DbService` |

### P0-3 共享 crate 去 UI 化审计

- 列出所有在 `[dependencies]` 引用 `tauri`、或在源码 `use tauri` 的共享 crate（目前已知 `omnipanel-panel`、`-s3`、`-server`、`-transfer` 有 tauri 痕迹，`omnipanel-ssh`/`-store` 直接依赖 `specta`）。
- 处理：tauri 依赖改 optional feature 或移到 `src-tauri` 内实现；`specta` derive 对 native 无害，可保留，后续从共享 crate 剥离。
- 产出：`docs/parity/shared-crate-audit.md`（逐 crate 结论）。

### P0-4 parity 清单工具化

- 脚本（PowerShell 或 Python，放 `native/scripts/`）从 `src-tauri/src/commands/**/*.rs` 抽取全部 `#[tauri::command]`（实测 789 个 / 96 个文件），输出 `docs/parity/commands.md`：`- [ ] 命令名 — 所属模块 — native 状态`。
- 同时抽取事件表（`frontend/src/ipc/events.ts`）与前端模块树，形成 `docs/parity/modules.md` 骨架。
- 以后每个模块迁移完成 = 对应条目全部勾选或标记 `deprecated`。

### P0 验收

- [ ] `cargo build --release -p omnipanel-native` 通过，运行效果与当前一致
- [ ] native 工作区 grep 不到对 `omnipanel-error/ssh/ai/db` 的本地副本
- [ ] `cargo check --workspace`（或至少 Tauri + native 两条 CI 任务）绿
- [ ] parity 清单文件已生成并纳入版本管理

## 2. P1：架构骨架 + 设计系统 v0（2–3 周）

- 新建 `omnipanel-app-core`：services 容器、事件总线、任务中心、settings、commands 注册表、类型出口（按架构文档 §4）。
- 新建 `omnipanel-ui`：主题令牌（浅色默认）+ 15 个基础控件 + VirtualTable + Dock 封装 + CommandPalette。
- 模块注册表与 `omnipanel-native` 壳（标题栏/侧栏/停靠/状态栏/多窗口骨架）。
- 把 MVP 的终端按新分层拆为 **`omnipanel-mod-terminal`**（UI）+ app-core 内终端 actor；作为其余模块的参考实现。
- **五个 spike（必须有书面结论，可独立小 PR）**：
  1. Dock 多标签拖拽/分割/关闭（gpui-component Dock 能力评估）。
  2. 10 万行虚拟表格滚动与内存。
  3. SQL/代码编辑器：高亮 + 补全 + 大文本性能（自研 vs 现成 crate）。
  4. Windows 中文 IME：输入框与终端两个场景。
  5. Markdown 渲染（AI 输出流式增量）。

**P1 验收**：terminal 模块运行在新架构上、既有回归全过；5 个 spike 结论入库；输出第一组性能基线（启动/内存/回显延迟/二进制体积）。

## 3. P2：竖切一——日常自用 alpha（4–6 周）

**范围（Tier 1）**

| 模块 | 现前端规模 | 主要内容 | 复用共享 crate |
|---|---|---|---|
| 壳/工作区 | workspace 9.3k | 窗口、侧栏、标签/停靠、设置、命令面板、快捷键 | `store` |
| 连接管理 | — | 连接 CRUD、加密保存、导入 | `store` + 原生 dialog |
| 终端 | 35.4k | 本地 PTY + SSH 会话、分屏、搜索、历史、补全、命令栏、inline AI 提案 | `ssh`、`ai`、`store`、`alacritty_terminal`（已有） |
| 数据库 | 99.5k | SQLite/Postgres/MySQL/Redis：连接、结构树、SQL 编辑器、结果网格、导出、执行日志 | `db` + `engine-*`、`store` |
| 服务器/SSH | 22.9k（先做概览/文件） | 主机列表、系统概览、SFTP 文件管理 | `ssh`、`transfer`、`stats` |
| AI 助理 | assistant 0.7k | provider 配置、对话、流式输出、工具提案/确认卡片、审计 | `ai`、`assistant`、`mcp` |
| 设置 | 2.3k | 外观/终端/模型/快捷键/关于 | `store` |

**P2 验收（go/no-go #1）**

- 上述范围 parity 清单 100% 勾选，关键路径有桌面实拍归档；
- 本人 Windows 真实使用 **连续 14 天**，无阻断性缺陷；
- 达到性能预算（启动 ≤ 500ms、空闲 ≤ 120MB、回显 ≤ 8ms、release ≤ 50MB）；
- 不通过则停留在 P2 修，不进入 P3。

## 4. P3：模块扩展（8–12 周，按优先级批量推进）

**Tier 2（先做）**

| 模块 | 现前端规模 | 复用共享 crate | 备注 |
|---|---|---|---|
| files 文件面板 | 10.5k | `everything`、`exec`、`store` | 需虚拟列表/预览 |
| knowledge 知识库 | 7.3k | `knowledge-source`、`s3`、`store` | Markdown 渲染依赖 P1 spike |
| docker | 16.6k | `docker` | 日志流/终端附着 |
| cloud 云 | 7.1k | `cloud`、`cloud-aliyun` + 插件 | 插件驱动 UI，需声明式渲染 |
| protocol | 10.6k | `protocol` | 串口/MQTT/WS 等 lab |
| tasks / workflow | 4.8k | `store`、`bg` | |
| tags / importer / share | 2.1k | `store`、`transfer` | |

**Tier 3（后做）**

| 模块 | 备注 |
|---|---|
| plugins / plugin-module / marketplace / studio | 声明式 UI + PanelHost 定案后再做 |
| agent-*（cursor/trae/opencode-go/workbuddy 等 sidecar） | 复用 `agent-session/proto` + 插件 runtime |
| clientSync / teamSync / team 资源 | 复用 `store` 同步/加密模块 |
| ai-gateway / runtime / server 控制台相关 | 按需，可放最后 |
| 多窗口 / quick_launcher / 托盘 / 全局快捷键 / 协议注册 | 壳能力，P3 中段集中做 |

**P3 验收（go/no-go #2）**：全模块 parity 审计表完成（每条要么勾选、要么显式 `deprecated/不做`）；插件 API 决策落地并至少迁移 plugin 1 个真实样例。

## 5. P4：收尾与切换（2–3 周）

1. 打包与安装器（Windows MSI/NSIS 优先）、签名、自动更新（替代 tauri-plugin-updater）。
2. 真实数据回归：用 `~/.omnipd` 副本在两端交替打开，验证格式零差异。
3. beta 通道放量 → 默认推荐；Tauri 版转维护（只修安全/阻断 bug）。
4. Web / Docker 渠道策略按 §11 决策另行处理。
5. 对外文档（README 中英、官网、CHANGELOG）按发版规范同步。

## 6. 并行开发规则（双轨期）

1. **共享 crate 只留一份**：任何改动保证 `src-tauri` 与 `native` 都编译通过（同一 workspace CI 天然强制）。
2. 共享 crate 禁止引入 `gpui`/`tauri`（除非 optional feature 且默认关闭）。
3. Tauri 侧冻结新增大功能，只做 bugfix/安全/小改进；新功能只进 native。
4. 两边数据结构变更同步改、同步发版；native 版本号从 `0.9.0-native.N` 起独立走预发布。
5. 每模块 Definition of Done：① 100% 共享 crate（无拷贝）；② parity 清单勾选 + 关键路径实拍；③ 无头 UI 测试；④ 纳入 `--self-test`；⑤ 性能预算达标；⑥ 文档记录。

## 7. 风险登记表

| 风险 | 概率 | 影响 | 对策 |
|---|---|---|---|
| gpui/gpui-kit 破坏性变更 | 高 | 中 | 精确锁版本；月度升级 PR；补丁 README 化；最大保留退路（Tauri 仍在） |
| 缺关键控件（编辑器/图表/PDF/Markdown） | 高 | 高 | P1 五个 spike 前置；选最简可用实现，后续再优化 |
| 中文 IME 在 GPUI 下的问题 | 中 | 高 | P1 第一天实测；必要时给上游提 issue/本地补丁 |
| 插件 UI（TS 生态）改造量 | 高 | 中 | 声明式 `contributes.ui` 先行 + PanelHost seam；复杂面板最后做 |
| Web/Docker 渠道存在用户 | 中 | 高 | 作为产品决策单列；v1 不承诺覆盖 |
| 双轨维护拖慢节奏 | 高 | 中 | 共享 crate 单源；Tauri 冻结大功能；给切换设时间盒 |
| P2 范围膨胀 | 中 | 中 | Tier 表为准，新增需求进 backlog 不进 P2 |
| 两端同写一份数据目录 | 中 | 中 | 同时间只开一端；开发用隔离 HOME；启动时检测锁 |

## 8. 首批可执行任务（P0 清单）

- [x] **D1**：拍板仓库拓扑（`omnipanel/native/` 并入原仓 workspace）
- [x] **D2**：迁入 MVP 代码到 `native/`，合并 `[patch.crates-io]`，`cargo check -p omnipanel-native --tests` 通过
- [x] **D3**：`omnipanel-error` 换共享源（`../../../crates/omnipanel-error`）
- [x] **D4**：`omnipanel-ssh` 换共享源并回归（反向移植 SHA-256 主机指纹校验 `connect_verified` / `probe_host_key` / `interactive_client_config`；154 测试通过）
- [x] **D5**：`omnipanel-ai-core` 换共享 `omnipanel-ai` 并回归（共享 SSE 分包多字节 UTF-8 截断 bug 已修）
- [x] **D6**：`omnipanel-db-sqlite` 换共享 `omnipanel-db`（`sqlite` feature + 导出 `SqliteDriver`）
- [x] **D7**：共享 crate tauri/specta 依赖审计表（`docs/parity/shared-crate-audit.md`：零 tauri 依赖）
- [x] **D8**：parity 清单生成脚本 + 首次生成 `docs/parity/`（`scripts/gen-parity.ps1`，789 命令 / 96 文件 / 34 事件 / 23 模块）
- [ ] **D9**：native CI job（`.github/workflows/native-ci.yml` 已建：`cargo check --tests` + 三个 crate 的 `cargo test`；待首次远端跑绿）
- [ ] **D10**：P1 架构骨架开工（app-core / ui 空壳 + terminal 模块迁移）

## 9. P0 执行记录（2026-12-17）

**结论：P0 完成（D1–D8 完成、D9 已建工作流待远端首跑、D10 待开工）。** 原生版已由主仓共享 crate 构建并运行。

| 项 | 结果 |
|---|---|
| 仓库拓扑 | MVP 迁入 `omnipanel/native/`，并入根 workspace（2 个成员 crate + 3 个 gpui `[patch.crates-io]`）；原 `omnipanel-native-mvp/` 仅作参考（target 已删） |
| 共享 crate | `omnipanel-error` / `omnipanel-ssh` / `omnipanel-ai` / `omnipanel-db(sqlite)` 全部换回 `../../../crates/*` 单源，零本地拷贝 |
| 反向移植 | `omnipanel-ssh` 吸收 SHA-256 主机指纹校验 `connect_verified()` / `probe_host_key()` / `interactive_client_config()` |
| 共享 bug 修复 | ① `omnipanel-ai` OpenAI SSE 流按字节缓冲整行再解码（原逐包 lossy 会截断中文/emoji）；`omnipanel-db` 导出 `SqliteDriver`；② native `terminal_settings` 将 Windows `canonicalize` 的 `\\?\` 归一化 |
| parity 清单 | `scripts/gen-parity.ps1` 可重跑：789 个 `#[tauri::command]` / 96 个命令文件 / 34 事件 / 23 模块（1238 文件、243,273 行） |
| 测试 | `omnipanel-app-services`: 113 passed；`omnipanel-native`: 44 passed；`omnipanel-ssh`: 154 passed |
| Windows 测试门控 | 依赖 `/bin/bash` + OSC133 夹具的 14 个 app-services 测试与 `app_input_regression.rs` 整模块加 `#[cfg(unix)]`（Linux 端仍跑）；gpui 0.3 将同一选中填充画成多个同几何 quad，工具栏断言按几何去重 |
| CI | `.github/workflows/native-ci.yml`：windows-latest 上 `cargo check --locked -p omnipanel-native --tests` + 三个 crate 的 `cargo test` |
| Release 运行 | `cargo build --release -p omnipanel-native` 7m25s 通过，产物 `target/release/omnipanel-native.exe`（43.3 MB）；实测启动后本地 terminal 正常进入 `PS C:\windows\system32>` |

**遗留 / 下一步（P1）**：`app-core` / `ui` 分层空壳与 `UiBridge`、设计系统 v1 组件、terminal 模块先行迁移、补齐 5 个 spike；CI 需推到远端验证一次。

## 10. P1 执行记录（2026-12-17，已完成）

**三轮完成：分层骨架落地 + 设计系统 v1 + 终端模块全部下沉 + 基础控件补齐 + 5 个 spike 书面结论 + 首组性能基线。**

**第一轮：分层骨架 + 设计系统 v1 + 终端模块首批迁移。**

| 层 | crate | 本轮内容 |
|---|---|---|
| 壳（bin） | `native/crates/omnipanel-native` | 依赖 `omnipanel-app-core` / `omnipanel-ui` / `omnipanel-mod-terminal`；新增 `modules.rs` 内置模块注册表（顶栏标题改为从注册表取）；`theme` / `icons` / `shell` 旧路径保留为兼容垫片 |
| 应用核心 | `native/crates/omnipanel-app-core`（原 `omnipanel-app-services` 重命名） | 新增 `events`（`AppEvent`/`AppEventKind`/`EventBus` 按主题订阅 + 滞后检测）、`commands`（`CommandRegistry` 前缀/关键词/分类/模糊检索）、`modules`（`ModuleDescriptor`/`ModuleRegistry`）、`app_core`（`AppCore` 聚合容器 + 内置命令）；原有终端/AI/DB/SSH 服务全部保留 |
| 设计系统 | `native/crates/omnipanel-ui`（新，仅依赖 `gpui-kit` + `tokio`） | `tokens`（官方浅色令牌 + 结构化 `Palette`）、`icons`（含 assets）、`components`（chrome/feedback 从壳迁入）、`widgets`（`Badge`/`SectionLabel`/`Kbd`/`Divider`）、`bridge`（`FrameCoalescer` 任意线程打脏 + `UiBridge` 按帧合并/唤醒/派发，单测验证 8 线程 2000 次 mark 只出 1 帧） |
| 终端模块 | `native/crates/modules/omnipanel-mod-terminal`（新） | `descriptor()`（id/title/icon/category/order）、`presentation`（输出预览/执行摘要）、`workspace_status`（状态栏纯函数）、`typography`（终端排版测量）；从壳中移出并删除原文件 |

**依赖边界实测（`cargo tree --depth 1`）**：`omnipanel-ui` → `gpui-kit` + `tokio`；`omnipanel-mod-terminal` → `gpui-kit` + `omnipanel-app-core` + `omnipanel-ui`。

**测试结果**

| crate | 结果 |
|---|---|
| `omnipanel-ui` | 5 passed（tokens/badges/bridge 合并与唤醒） |
| `omnipanel-mod-terminal` | 23 passed（descriptor + presentation + workspace_status + view/document/selection/keys，含富文本渲染测试） |
| `omnipanel-app-core` | 120 passed（原 113 + 新增 events 3 / commands 2 / modules 1 / app_core 1） |
| `omnipanel-native` | 23 passed（较 P0 的 44 少 21 个：纯函数测试随 `workspace_status`/`presentation` 迁入终端模块，视图/文档/选区/按键测试随 TerminalView 系列迁入，净迁移 16 + 5） |
| Release | `cargo build --release -p omnipanel-native` 通过；`--locked` 检查通过；实机启动验证通过（界面与 P0 一致） |

**本轮踩坑**：`gpui_kit::*` 会带入同名 `test` 属性宏，测试模块里 `use super::*` 会导致 `#[test]` 递归展开——UI crate 的测试改为显式导入。

**第二轮（同日）完成：终端视图层迁入模块 crate + 输出 pump 接入 `UiBridge`。**

| 项 | 内容 |
|---|---|
| 终端视图迁移 | 壳内 `terminal_view.rs`、`terminal_document.rs`、`document_selection.rs`、`keys.rs` 移入 `omnipanel-mod-terminal`（`view`/`document`/`selection`/`keys`），壳 `main.rs` 以 `use omnipanel_mod_terminal::…` 别名接回旧路径；原文件从 bin 删除。模块 crate 新增 dev-dependency `gpui`（`test-support`，包名 `gpui-test`）以运行 `selection` 的 `TestAppContext` 富文本渲染测试 |
| 输出 pump 改造 | `NativeApp` / `GuiBootstrap` 增加 `bridge: UiBridge`（`run_gui` 以 `UiBridge::new_with_runtime(Some(handle))` 创建）；`start_pump` 由 GPUI 主线程每 16ms `try_recv_all()` 轮询改为：Tokio 任务每 8ms 读 `SshLink`，非空批次送 `tokio::sync::mpsc` 并 `bridge.mark()`，对端关闭时发送空批次收尾；GPUI 前台 `cx.spawn` 循环 `bridge.notified().await` → `bridge.begin_frame()` → drain mpsc 合并为一个更新闭包，按帧合并重绘；会话被替换/代次不匹配时退出逻辑与原实现保持一致 |
| 验证 | `cargo check -p omnipanel-native -p omnipanel-mod-terminal --tests` 通过；`cargo check --locked -p omnipanel-native --tests` 通过；全量单测 120（app-core）+ 23（mod-terminal）+ 5（ui）+ 23（native）passed；release 构建通过（43.5MB）；explorer 启动实机验证，终端可交互输入 `echo p1b-pump-ok` 并正常回显、提示符恢复 |

**第三轮 / P1 收尾（同日，已完成）**

| 项 | 内容 |
|---|---|
| 终端会话层下沉 | 壳内 `terminal_session.rs` / `terminal_controls.rs` / `terminal_toolbar.rs` 移入 `omnipanel-mod-terminal`（`session` / `controls` / `toolbar`），内部路径改接 `omnipanel_ui::tokens` 与模块内 `document`/`selection`/`presentation`；壳删除原文件，`main.rs` 以别名接回。`omnipanel-mod-terminal` 现承载终端全部视图与会话编排，bin 只保留 GPUI 壳集成与其余模块 UI |
| 输出泵 actor 下沉 | 新增 `omnipanel-app-core/src/output_pump.rs`：`OutputSource` / `PumpBatch` / `PumpDrain` / `OutputPump`（`spawn` / `spawn_on` / `spawn_on_with_interval` / `try_drain`）；`app.rs::start_pump` 改用 `OutputPump::spawn_on` + `try_drain`。**随收尾优化为事件驱动**：`SshLink` 实现 `wait_event` 直接 `recv().await`（默认 8ms 仅作空闲等待上限），不再每 8ms 轮询；关闭时发送 `closed` 批次并退出；FakeSource 单测验证多批次合并与关闭信号 |
| 基础控件补齐 | 新增 `omnipanel-ui/src/controls/{mod,tabs,overlay,command_palette}.rs`：`tabs`（TabItem/badge/disabled/clamp_selection）、`popover`（封装 gpui-component Popover）、`MenuItem`/`MenuState`/`menu_panel`、`DialogModel`/`dialog_overlay`、`ToastKind`/`ToastQueue`/`toast_stack`、`CommandPaletteState` + `score_entry`（精确 > 前缀 > 包含 > 关键词 > 模糊子序列）+ 禁用项跳过/回绕确认；均带 token 样式与单测 |
| 5 个 spike 书面结论 | 新增 `docs/spikes/{README,01-dock,02-virtual-table-100k,03-sql-editor,04-windows-ime,05-markdown-stream}.md` 与 `scripts/spikes/{spike_100k_table,spike_markdown_stream}.rs`。结论：① Dock 复用 `gpui-base::dock` + `gpui-component::dock::DockSkin`，P2 做薄封装；② 10 万行可放内存但保持分页 ≤500 行/页、单元格改 `SharedString`；③ SQL 编辑器复用 `gpui-component::input` + 启用 `syntect`，大文本后台 + 150ms 防抖；④ Windows IME 底层 `WM_IME_*` 已实现，P2 为 TerminalView 实现 `EntityInputHandler` 桥接；⑤ Markdown 采用块级增量 + 稳定块缓存，48B 分片实测约 207× 提速 |
| 性能基线 | 新增 `docs/PERF-BASELINE.md`、`scripts/bench-baseline.ps1`、`examples/echo_latency.rs`。release 体积 **43,588,608 字节（41.57MiB，预算 ≤50MB）**；空闲 WorkingSet **92.5–96.4MB**（Private 73–86MB，预算 ≤120MB）；启动进程创建→窗口可见脚本复测 **792–978ms**（此前人工抽样 478–653ms，≤500ms 预算未稳定达标）；PTY 回显稳态中位 **10.5–15.3ms**（PowerShell/ConPTY 自身约 10ms；`OutputPump` 路径与直读差 <1ms） |
| 验证 | `cargo check --locked -p omnipanel-native --tests` 通过；全量单测 **184 passed**：`omnipanel-app-core` 121 + `omnipanel-ui` 17 + `omnipanel-mod-terminal` 27 + `omnipanel-native` 19；`cargo build --release -p omnipanel-native` 通过 |

**P1 剩余 / 已知缺口（转入 P2 开头处理）**：
1. 冷启动未稳定达 ≤500ms：P2 先做阶段耗时剖析（GPUI 初始化、runtime、本地 PTY spawn、配置/DB 读取），延迟非首屏初始化；
2. 回显预算口径校验：当前 PowerShell/ConPTY 环回本身约 10ms，超出 ≤8ms；P2 评估本地预测回显、轻量 shell 基准或校正为「输出到画面」延迟预算；
3. 启用 `syntect` 后复测体积（余量约 8.4MiB）与高亮首帧耗时；
4. 进入 P2：DockHost 薄封装 + terminal Panel 适配、SQL/Markdown/IME 按 spike 结论落地。

