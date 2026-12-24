# OmniPanel 下一代（GPUI 原生）整体架构设计 v0.1

> 状态：草案（2026-12-17）｜基线：omnipanel **0.8.72**、omnipanel-native-mvp（2026-11-23 封存）、gpui-kit **1.0.0**、gpui **0.3.0**、rustc **1.99.1**
> 配套文档：[NEXTGEN-MIGRATION-PLAN.md](./NEXTGEN-MIGRATION-PLAN.md)

## 1. 目标与非目标

**目标**

1. 用纯 Rust + GPUI 重写 UI 层，与现役 Tauri 版**并行演进**、共享同一个 Rust 领域内核。
2. 原生性能：低内存、60/120fps、大列表/大结果集虚拟化、终端直绘。
3. 单语言栈：UI 与服务层同仓同语言，去掉 IPC 序列化边界和 specta 类型生成。
4. 数据兼容：沿用 `~/.omnipd` 目录与全部存储格式，两套客户端可读同一份数据。
5. AI 优先：助理/工具调用/提案确认是每模块的一等能力，沿用“AI 只建议、用户确认才执行”的安全不变量。

**非目标（v1 不做）**

- 不替换 Docker Web 版渠道（产品决策另议，见 §11）。
- 不做动态加载的第三方原生 UI 插件（插件 UI 方案见 §8）。
- 不追求一次性对齐 23 个前端模块（用垂直切片分批交付）。

## 2. 现状盘点（AS-IS，实测）

| 资产 | 规模 | 说明 |
|---|---|---|
| `frontend/`（React 19 + MUI + dockview + xterm + CodeMirror + Milkdown…） | 2246 个 ts/tsx，约 **40.3 万行**，23 个功能模块（modules 目录 1238 文件 / 24.3 万行） | UI 全部在 WebView |
| `src-tauri/` | 129 个 rs，约 **5.6 万行**，**789 个 `#[tauri::command]`**（96 个命令文件） | Tauri 壳 + 命令编排 |
| `crates/`（共享领域内核，30 个） | 约 **15.0 万行** | 多数无 UI 依赖；`omnipanel-panel/-s3/-server/-transfer` 存在 tauri 字样/依赖需审计；`omnipanel-ssh/-store` 等直接依赖 specta |
| `plugins/`（约 38 个） | `plugin.json` 声明 kind/runtime：cloud×10、engine/inproc×6、agent/sidecar×5、panel×3、addon×3、engine/sidecar×2… | 含 JS 逻辑（`logic.js`）与 sidecar 二进制 |
| `omnipanel-native-mvp/` | 6 个 crate，约 **4.5 万行**（含测试） | 终端 / SQLite / AI 核心 / 设置 / 命令栏，已验证可跑 |

MVP 的 4 个领域 crate 是 0.8.58 时期的**拷贝**，已开始漂移（如 `omnipanel-error` 一致，`omnipanel-ssh` 已不同、`lib.rs` 哈希不一致），必须回到共享源。

规模前 10 的前端模块（决定切片顺序的关键事实）：

| 模块 | 行数 | 模块 | 行数 |
|---|---|---|---|
| database | 99,461 | protocol | 10,616 |
| terminal | 35,443 | workspace | 9,322 |
| server | 22,928 | knowledge | 7,316 |
| docker | 16,574 | cloud | 7,103 |
| files | 10,457 | plugins+plugin-module | 7,674 |

## 3. 总体原则

1. **内核共享、单片拷贝**：领域能力只存在于 `crates/omnipanel-*`，两端都依赖它，绝不再复制源码进 native。
2. **单向依赖、可裁剪**：`bin → modules → ui / app-core → 领域 crate`；每个 module 可独立摘除（只留注册表一行）。
3. **UI 线程不做 I/O**：GPUI 主线程只做渲染和输入；所有阻塞/异步工作归 Tokio 与 session actor。
4. **服务即 actor**：每个终端会话 / 数据库连接 / SSH 会话由单个 actor 任务持有状态，命令走 channel，避免全局锁。
5. **事件驱动 + 节流**：服务端只发结构化事件；高频流（终端输出、查询进度）在桥接层合并，每帧最多 notify 一次。
6. **数据格式唯一**：`~/.omnipd` 与 schema 不变，原生端只是另一个客户端。
7. **每模块可验收**：parity 清单 + 无头 UI 测试 + `--self-test` + 人工桌面实拍，四件套才算完成。

## 4. 分层与 crate 规划

```
omnipanel/                                  （单仓库、单 Cargo workspace）
├─ crates/                                    现有共享领域内核（不动/逐步净化）
│   omnipanel-error, store, ssh, db(+engine-*), db-sync, docker, ai, assistant,
│   mcp, protocol, s3, cloud*, gateway, plugin*, everything, transfer, panel, server, presence, …
├─ src-tauri/ + frontend/                     现役 Tauri 客户端（并行维护，逐步冻结）
└─ native/                                    ★ 下一代工作区
    ├─ omnipanel-native/                      可执行壳（bin）
    ├─ omnipanel-app-core/                    应用服务层（无 UI 依赖，可无头测试）
    ├─ omnipanel-ui/                          设计系统 + 基础控件 + 图标/主题
    ├─ omnipanel-ui-test/                     （可选）UI 测试工具与快照辅助
    └─ modules/
        ├─ omnipanel-mod-terminal/
        ├─ omnipanel-mod-database/
        ├─ omnipanel-mod-server/
        ├─ omnipanel-mod-docker/
        ├─ omnipanel-mod-assistant/
        ├─ omnipanel-mod-settings/
        └─ …（P2/P3 逐个增加）
```

**依赖方向（硬约束，CI 用 `cargo tree` 或架构测试校验）**

- `omnipanel-native` → `modules/*`、`omnipanel-ui`、`omnipanel-app-core`
- `modules/*` → `omnipanel-ui`、`omnipanel-app-core`（**禁止**直接依赖 `omnipanel-store/ssh/db/...`；领域数据类型由 `app-core::types` 统一 re-export）
- `omnipanel-ui` → 仅 `gpui-kit` / `gpui`（不得出现任何业务 crate）
- `omnipanel-app-core` → 共享领域 crate
- 共享领域 crate → **禁止**反向依赖 `gpui` / `tauri` / `native/*`

**`omnipanel-app-core` 的职责**（相当于现役 789 个命令 + 前端 store 编排层的原生等价物）

| 子模块 | 内容 |
|---|---|
| `services` | 服务容器：`AppServices { store, ssh, db, docker, ai, plugin_host, … }`，按需惰性初始化，`Arc` 共享 |
| `sessions` | 会话注册表：`SessionId`（终端 / SSH / 数据库连接 / 传输任务），每会话一个 actor + 取消令牌 |
| `events` | 强类型 `AppEvent` 枚举 + 订阅分发（`broadcast`/按需 mpsc） |
| `tasks` | 后台任务中心：进度、取消、历史（对齐现有 bg_task） |
| `settings` | 设置读写（复用 `omnipanel-store` 的 JSON/DB 布局）与热更新通知 |
| `commands` | 全局命令/动作注册表（命令面板数据源） |
| `types` | 领域类型的唯一对外出口（模块不直接碰领域 crate） |

## 5. 运行时与并发模型

```
 ┌──────────────────────────── GPUI 主线程 ─────────────────────────────┐
 │  Window(s) → NativeApp(壳) → Dock/ModuleView(Entity+Render)          │
 │  输入 → gpui action → 调 app-core API（非阻塞）或 spawn 异步任务      │
 └───────────────▲───────────────────────────────────┬──────────────────┘
                 │ UiBridge：weak entity + notify     │ async 调用 / 订阅
                 │ （按帧合并，最多 1 次/帧）             ▼
 ┌──────────────────────────── Tokio 运行时（多线程） ────────────────────┐
 │  AppCore(AppServices)                                                │
 │   ├─ session actors：terminal / ssh / db / docker / transfer         │
 │   ├─ 后台任务（索引、同步、AI 流式生成）                               │
 │   └─ event bus（typed AppEvent，按 topic 分发）                       │
 └───────────────────────────────────┬──────────────────────────────────┘
                                     ▼
                         crates/ 共享领域内核（store/ssh/db/ai/…）
```

- **主线程**：只做渲染、命中/焦点、轻量状态更新。单次回调 > 2ms 视为缺陷。
- **Tokio**：启动时建一个全局 `Runtime`（worker 数 = min(核数-1, 8)，线程名 `omni-io-*`），所有服务在其上；CPU 密集（VT 解析、diff、大 JSON）进 `spawn_blocking` 或独立线程。
- **Session actor**：每个会话独占状态（PTY 句柄、VT 缓冲、连接池借用），外部通过 `mpsc::Sender<SessionCmd>` 操作，`oneshot` 回执；actor 退出即资源回收。
- **UiBridge（唯一允许 UI 碰 Tokio 的薄层）**：
  - `bridge.call(fut)`：在 tokio 执行，完成后回主线程更新 Entity；
  - `bridge.subscribe(stream)`：把 `AppEvent`/流式数据转成 Entity 更新；
  - 高频流做**合并**：终端输出在 actor 内喂 VT，UI 只拿“脏行/快照”，`notify` 合并到每帧一次；DB 结果按页（如 500 行）入 Entity。
- **OutputPump（P1 已落地，位于 `omnipanel-app-core`，无 UI 依赖）**：Tokio 后台任务事件驱动等待 `OutputSource`（`SshLink` 直接 `recv().await`，默认 8ms 仅作空闲关闭检查上限），一轮内合并已就绪批次，经无界 mpsc 送入主线程并调用 `wake()`（即 `UiBridge::mark`）；GPUI 主线程 `try_drain()` 一次取走并在同一更新闭包内刷新视图。终端会话层（`session`/`controls`/`toolbar`）与视图/文档/选区/按键编码均已下沉到 `omnipanel-mod-terminal`，壳只负责 GPUI 窗口集成。
- **取消**：所有长任务带 `CancellationToken`；窗口关闭/标签关闭/用户取消统一走同一路径。

### 数据流示例：终端键入

`按键 → TerminalView Entity 更新本地预测/发送 SessionCmd::Write → 终端 actor 写 PTY → 读线程解析 VT → 批量发布 TerminalEvent { dirty } → UiBridge 合并 → Entity 通知下一帧只重绘脏行`

## 6. 模块系统与 UI 架构

**模块注册表**

```rust
pub struct ModuleDescriptor {
    pub id: &'static str,              // "terminal" / "database" ...
    pub title: &'static str,           // i18n key
    pub icon: IconId,
    pub category: ModuleCategory,      // Core / Tool / Cloud / Plugin
    pub open: fn(&mut Window, &mut App, Arc<AppCore>) -> Entity<dyn ModuleRoot>,
}
```

- 每个模块是独立 Entity 树（`ModuleRoot: Render`），状态自带；**模块间不直接引用**，只通过 `AppCore` 事件协作（对应现役“新 store 禁止 import modules”的规则）。
- 贡献点（Contributions）：Dock 面板、侧栏树节点/分组、状态栏项、设置页、命令面板条目、快捷键、AI 工具。
- 多窗口：`WindowKind = Workspace | ModuleWindow(module_id)`，窗口只是 `AppCore` 的不同视图，共享会话与状态；为 `module_window`、`quick_launcher` 预留。
- 路由：无 URL 路由器；工作区布局（打开的面板/标签/分割）持久化到 store。

**`omnipanel-ui` 设计系统**

- 主题令牌：`bg / surface / surface-2 / border / text / text-muted / accent / status-* / radius / spacing / font-*`，浅色为默认（对齐现役浅色终端风格），支持深色与密度档。
- 字体：正文用开源中文字体（打包 Noto Sans SC 子集），等宽用 JetBrains Mono / Cascadia Mono；统一行高与 fallback。
- 基础控件：P1 已落地 `omnipanel-ui::{tokens,icons,components,widgets,controls,bridge}`——`Badge`/`SectionLabel`/`Kbd`/`Divider`、Tabs、Popover、Menu、Dialog、Toast、CommandPalette，以及基于 gpui-kit 1.0 自带的 Button/Input/Select/Checkbox/Switch/Tooltip/Progress/Tree/Table 等；P2 继续薄封装 DockHost（`gpui-base::dock`）、VirtualTable 查询委托（`SharedString` + 分页 ≤500 行）、EmptyState 等。
- 高风险控件（spike 已出书面结论，见 `docs/spikes/`）：SQL/代码编辑器复用 `gpui-component::input` + 启用 `syntect`（后台解析 + 150ms 防抖）；Markdown 采用块级增量 + 稳定块缓存；Windows IME 在终端侧实现 `EntityInputHandler` 桥接；图表、PDF 预览、图片/十六进制预览、复杂表单留待后续评估。
- 动效：120–180ms 过渡，统一缓动令牌；不使用逐帧轮询。

**i18n**：沿用 `frontend/src/i18n` 的词条组织结构，在 `omnipanel-ui` 提供 `t(key, args)`；v1 至少 zh-CN + en 两套。

## 7. AI 架构

- **内核复用**：`omnipanel-ai`（provider/模型/工具协议）、`omnipanel-assistant`（会话载荷）、`omnipanel-mcp`、`omnipanel-agent-session/-proto`；助理循环继续跑在 `app-core` 的 actor 里，不在 UI 线程。
- **事件协议**：`TokenDelta | ToolCallProposed | ToolStarted | ToolResult | ApprovalRequired | Done | Error`，UI 只是渲染器。
- **安全不变量不变**：AI 只提议、用户显式确认才执行；危险操作二次确认；审计写 `ai_trace`。
- **形态**：独立助理面板 + 各模块内联（终端命令栏提案、SQL 编辑器 inline AI、错误解释）；统一“提案卡片”组件。
- **模型配置**：读取共享 store 中的 provider 配置，支持真实 provider 与 mock 两种模式做自动化测试。

## 8. 插件架构（分阶段）

- **v1（P2/P3 初）**：只带**内置编译期模块**，不动态加载 UI。
- **后端能力复用现有插件内核**：`omnipanel-plugin` / `-plugin-host` / `-plugin-js` / `-plugin-wasm` / `-plugin-pkg`——sidecar agent、engine、cloud `logic.js` 等继续用既有 runtime 跑，与 UI 解耦。
- **插件 UI**：
  1. 先做**声明式 UI**：沿用 `plugin.json` 的 `contributes.ui`（connectionForm 字段 schema 等）由原生通用渲染器出界面；
  2. 对现役 `panel/*` 这类复杂插件面板，在 `omnipanel-ui` 预留 `PanelHost` 抽象（原生面板 / 受控 WebView 两种实现，P3 spike 后二选一或并存）。
- 第三方原生 UI 插件（WASM component model 等）不在 v1 范围。

## 9. 数据与持久化

- 复用 `omnipanel-store` 的目录与格式：`~/.omnipd/store/teams/{scope}/omnipanel.db`、`database/connections.json`、`mcp/services.json`、密钥保险箱等全部不动。
- 开发/测试用独立 `HOME` 或 `OMNIPANEL_HOME` 隔离；**同一时间只开一端写正式数据目录**（WAL 能多进程读，但两端内存缓存会分叉），已在文档和启动检查里写明。
- 迁移：无 schema 迁移；若某期必须加字段，先改共享 crate 并在 Tauri 端同样升级。

## 10. 工程化

| 主题 | 约定 |
|---|---|
| 工具链 | `rust-toolchain.toml` 锁 1.99.1；`Cargo.lock` 提交；不要求 nightly |
| 上游依赖 | gpui-kit / gpui **精确锁版本**；本地 `[patch.crates-io]` 只保留有注释、有 README 记录的最小集（目前 gpui、gpui-macros、gpui-pre-macros 3 个 + 原有 specta 系列） |
| 升级节奏 | 每月一次 gpui-kit 升级 PR，看 changelog → bump → 跑全套无头测试与桌面冒烟 |
| CI | Windows 为主（用户主战场），Linux/macOS 至少 `cargo check`；`-p omnipanel-native` 与 Tauri 任务互不阻塞 |
| 测试金字塔 | ① 共享 crate 单测；② app-core 无头集成测试（临时 HOME + loopback fixture）；③ gpui-kit test-support 无头 UI 测试（模拟点击/按键 + `debug_bounds`）；④ `--self-test` CLI 套件（沿用 MVP 惯例）；⑤ 每里程碑人工桌面实拍归档 |
| 可观测 | `tracing` 滚动日志 + 崩溃/panic 落盘 + 调试构建悬浮性能面板 |
| 性能预算（P1 基线已测，详见 `docs/PERF-BASELINE.md`） | 冷启动到首帧 ≤ 500ms（实测 792–978ms，未稳定达标，P2 剖析）；空闲内存 ≤ 120MB（实测 92.5–96.4MB）；本地终端回显 ≤ 8ms（PTY 环回稳态中位 10.5–15.3ms，PowerShell/ConPTY 自身约 10ms，`OutputPump` 附加 <1ms，P2 校正口径/优化）；10MB/s 输出不掉帧、10 万行表格滚动 60fps 待 P2 实测；release 二进制 ≤ 50MB（实测 41.57MiB）；增量构建 ≤ 10s |

## 11. 风险与待决问题

| # | 问题/风险 | 说明 | 建议 |
|---|---|---|---|
| 1 | 仓库拓扑 | 独立仓 path 依赖 vs 并入 omnipanel 仓 `native/` | **建议并入原仓单 workspace**：原子改共享 crate、单 CI、单 lock；MVP 本就未入 git，迁入无历史成本 |
| 2 | Web / Docker 版渠道 | GPUI 替代不了浏览器分发 | 产品决策；v1 默认“原生只做桌面”，Web 线另立议题 |
| 3 | 插件 UI | 35+ 插件是 TS/React | 声明式 UI 先行 + PanelHost seam；P3 出结论 |
| 4 | 缺控件 | 编辑器 / 图表 / PDF / Markdown | P1 spike 已出结论（见 `docs/spikes/`）：Dock 复用 `gpui-base::dock`，编辑器复用 `gpui-component::input` + `syntect`，Markdown 块级增量；P2 落地 |
| 5 | 中文 IME | GPUI 0.3 输入法在 Windows 的实际表现 | P1 已确认 `gpui-pre-windows` 实现 `WM_IME_*` 组合态，终端缺 `EntityInputHandler` 桥接；P2 落地 |
| 6 | 上游 API 漂移 | 0.3.0 已需 3 个稳定版补丁 | 锁版本 + 月度升级 + 补丁最小化 |
| 7 | 双轨维护成本 | 两套 UI 并行期 | 共享 crate 单源；Tauri 新大功能冻结；给切换设时间盒 |
| 8 | 视觉一致性 | 沿用现役观感还是新设计语言 | 建议沿用信息架构与浅色风格，细节按 `omnipanel-ui` 令牌规范化 |

## 12. 现役概念 → 新架构映射（迁移对照）

| 现役（Tauri + React） | 下一代（GPUI 原生） |
|---|---|
| React 组件树 / hooks | `Entity<T>` + `Render`，模块自持状态 |
| zustand stores | module Entity 状态 + `app-core` 服务状态 |
| dockview | gpui-component `Dock` 封装（P1 spike） |
| xterm.js | `alacritty_terminal` + GPUI 自绘（MVP 已验证） |
| `commands.*`（specta 绑定）+ invoke | `AppCore` 直接方法调用，无 IPC/序列化 |
| `app.emit` / Channel 事件 | `AppEvent` + UiBridge（按帧合并） |
| Tauri 789 个 command | `app-core` 服务方法（按 parity 清单 1:1 迁移） |
| React Router 路由 | 模块注册表 + 窗口/标签布局持久化 |
| tauri-plugin-dialog/fs/updater/single-instance… | 原生 Rust crate / gpui-kit 能力，逐个替换 |
| `@omnipanel/plugin-ui` 插件面板 | 声明式 `contributes.ui` 原生渲染器（+PanelHost seam） |

