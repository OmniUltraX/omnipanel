# OmniPanel Native（下一代 GPUI 原生客户端）

本目录是 OmniPanel 的下一代纯 Rust / GPUI 桌面客户端，与现役 Tauri 客户端（`src-tauri/` + `frontend/`）**并行开发、共享 `crates/*` 领域内核**。

- 架构设计：[docs/NEXTGEN-ARCHITECTURE.md](docs/NEXTGEN-ARCHITECTURE.md)
- 迁移规划（P0–P4）：[docs/NEXTGEN-MIGRATION-PLAN.md](docs/NEXTGEN-MIGRATION-PLAN.md)
- 迁移 parity 清单：[docs/parity/](docs/parity/)（由 `scripts/gen-parity.ps1` 生成）
- 技术 spike 结论：[docs/spikes/README.md](docs/spikes/README.md)（Dock、10 万行表格、SQL 编辑器、Windows 中文 IME、Markdown 流式）
- 性能基线：[docs/PERF-BASELINE.md](docs/PERF-BASELINE.md)（`scripts/bench-baseline.ps1` 复现）
- 历史 MVP 文档（ROUND1–15、ADR-010/011、验收矩阵）：[docs/](docs/)

## 目录

```
native/
├─ crates/
│  ├─ omnipanel-native/              可执行壳（GPUI 窗口/输入/渲染，gpui-kit 1.0 + gpui 0.3）
│  ├─ omnipanel-app-core/            应用核心（无 UI 依赖：终端服务、输出泵 `output_pump`、事件总线、命令注册表、模块元数据、任务门控）
│  ├─ omnipanel-ui/                  设计系统 v1（tokens/icons/chrome/widgets/controls + UiBridge，仅依赖 gpui-kit 与 tokio）
│  ├─ modules/
│  │  └─ omnipanel-mod-terminal/     终端模块（descriptor + 展示投影/状态文本/排版 + TerminalView + 文档/选区/按键编码 + 会话/控件/工具栏）
│  └─ patches/                       上游 gpui 系列的 stable-rustc 最小本地补丁（见 patches/README.md）
├─ docs/                             架构、迁移规划、parity 清单、spikes 结论、性能基线、MVP 历史文档
├─ scripts/                          gen-parity.ps1、bench-baseline.ps1、spikes/
└─ crates/omnipanel-app-core/examples/echo_latency.rs   回显延迟基准示例
```

> 依赖方向（硬约束）：`omnipanel-native → modules/* + omnipanel-ui + omnipanel-app-core`；
> `modules/* → omnipanel-ui + omnipanel-app-core`；`omnipanel-ui → gpui-kit/gpui + tokio`（不得依赖业务 crate）；
> `omnipanel-app-core → crates/* 共享领域内核`。
>
> 现状（**P1 已完成**）：分层骨架（app-core / ui / mod-terminal / bin）、事件/命令/模块注册表、设计系统 v1、`UiBridge` 按帧合并、终端视图与会话层（`view`/`document`/`selection`/`keys`/`session`/`controls`/`toolbar`）已全部迁入 `omnipanel-mod-terminal`；输出泵 `OutputPump` 下沉到 `app-core` 并改为 `SshLink::recv().await` 事件驱动；`omnipanel-ui` 补齐 Tabs / Menu / Popover / Dialog / Toast / CommandPalette；5 个 spike 书面结论与首组性能基线已入库。

## 与共享内核的关系（P0 已切换）

`omnipanel-app-core`（原 `omnipanel-app-services`）直接依赖原仓库共享 crate（原 MVP 中的 4 个拷贝 crate 已删除）：

| 能力 | 共享 crate | 备注 |
|---|---|---|
| 错误模型 | `crates/omnipanel-error` | 原拷贝逐字节一致 |
| SSH | `crates/omnipanel-ssh` | native 的主机指纹 pin（`connect_verified` / `probe_host_key` / `interactive_client_config`）已反向移植进共享 crate |
| AI | `crates/omnipanel-ai` | 原 `omnipanel-ai-core`（0.8.58 抽取）删除；SSE 走共享 `providers::openai::parse_sse_line` |
| 数据库 | `crates/omnipanel-db`（`default-features=false, features=["sqlite"]`） | 原 `omnipanel-db-sqlite` 删除；共享 crate 新增 `pub use sqlite::SqliteDriver` |

## 构建与运行（Windows）

在仓库根目录（`C:\Users\chaoj\dev\omnipanel`）：

```powershell
cargo check -p omnipanel-native --tests     # 类型检查（含单测）
cargo test -p omnipanel-app-core            # 应用核心（事件/命令/模块/服务）
cargo test -p omnipanel-ui                  # 设计系统 + UiBridge
cargo test -p omnipanel-mod-terminal        # 终端模块
cargo build --release -p omnipanel-native   # 发布构建
cargo build --release -p omnipanel-app-core --example echo_latency   # 回显延迟基准示例
pwsh -NoProfile -File native\scripts\bench-baseline.ps1              # 性能基线复现
.\target\release\omnipanel-native.exe        # 从桌面上下文（explorer）启动以获得可用 ConPTY
```

- 工具链：stable **rustc 1.99.1**（无需 nightly；`gpui` / `gpui-macros` / `gpui-pre-macros` 用 `native/crates/patches/` 的最小补丁）。
- 补丁入口集中在仓库根 `Cargo.toml` 的 `[patch.crates-io]`。
- 本地 PTY 在无桌面会话的直接子进程里会报 ConPTY `HRESULT -2147024890`，请用 `explorer.exe` 启动或从资源管理器双击运行。

## 外观：双主题与 Windows Acrylic

保留紧凑布局（40 侧轨 / 248 资源栏 / 30 标题与标签 / 28 工具条 / 22 状态栏）与原有浅色观感，并补齐：

- **双主题**：`omnipanel-ui` 的 `tokens.rs` 提供浅色（默认）与深色两套语义令牌，所有界面改为动态读取当前生效调色板；终端默认色与 ANSI 16 在深色下自动映射。
- **DWM 亚克力**：`window_material.rs` 优先 Win11 `DWMWA_SYSTEMBACKDROP_TYPE=3`，失败依次回退 Mica、经典 `SetWindowCompositionAttribute`，最终回退不透明；同步暗色标题栏、窗口圆角与边框颜色。根窗口低 alpha 着色、壳层玻璃 alpha、主工作区透明，终端画布只铺一层 alpha，避免多层叠加发灰。
- **三档强度**：清透 / 标准（默认） / 沉稳；在 Acrylic 下调节窗口底色、壳层与终端底色的透明度。
- **设置入口**：`Ctrl+,` 打开终端设置，顶部「外观」区可即时切换主题、窗口材质（亚克力/标准）与强度，变更立即应用并写入 `<data_root>/appearance.json`（默认 `~/.omnipd-native/appearance.json`）；系统不支持亚克力时自动回退标准外观。
- **验收覆盖环境变量**（只读覆盖，不写回配置）：`OMNIPANEL_NATIVE_THEME=light|dark`、`OMNIPANEL_NATIVE_MATERIAL=acrylic|opaque`、`OMNIPANEL_NATIVE_ACRYLIC=clear|standard|deep`。