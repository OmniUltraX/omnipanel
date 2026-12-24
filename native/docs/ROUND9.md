# 第九轮：原生终端 workbench 呈现（不是测试面板）

日期：2026-11-12（中国标准时间 / Asia/Shanghai）
切片：`round9-workbench-chrome`
基线：官方 0.8.58（**不是** 0.8.59 全量对齐，也不宣称完全可用）
工作副本：`/workspace/omnipanel-native-mvp`（不写回官方树、不提交、不发版、不接真实 SSH / 生产钥匙 / 外部 AI）

用户 t31u 看过第八轮截图后明确批评「连玩具都不算，太拉了」。这是方向校正：原 t26/t27 授权仍是对齐官方 Tauri 可日用终端 / 数据 / AI，不是继续刷夹具单测或加测试按钮。本切片只收束原生 shell 呈现的实质改善。父将做截图视觉验收；若仍像旧测试面板即不通过。本阶段不打新 tar 包。

第八轮 / 8b 结论不得套用到本 binary。8b 粘贴已落盘且自动测通过，但 **GUI 仍未验收**，保留 `dist/omnipanel-native-round8b-101904` 与 `dist/omnipanel-native-round8-094849`。

## 产物

- 保留副本：`dist/omnipanel-native-round9-102623`（inode 556492，nlink 1，与 target / 094849 / 8b-101904 不是同一 inode）
- 精确 mtime：**2026-11-12 10:26:23.748691287 +0800**（中国标准时间 / Asia/Shanghai）
- 大小：196929336 字节
- SHA256：`c4569881b85806c3e83020dd60239f7e0deffb860285e5959646b36a3bcdd023`
- `--help`：`Slice: round9-workbench-chrome (2026-11-12)`
- 身份旁路：`dist/omnipanel-native-round9-102623.IDENTITY`
- 编译：`cargo +stable`，rustc 1.99.1（58cf8f9c3），`target-rs199`，`-j1`，`CARGO_INCREMENTAL=0`，`RUSTFLAGS="-C debuginfo=0"`。未执行 `rustup default`。
- 本阶段无新 tar。

## 官方 0.8.58 取证 → 本轮对应（只读 `/workspace/omnipanel-docker-check/fixed`）

取证来源包括：`frontend/src/styles/tokens.css`（`--sidebar-w: 56px`、`--sidebar-expanded: 220px`、`--topbar-h: 44px`、`--resource-rail-w: 260px`、`--server-sidebar-w: 220px`、`--term-ai-card-shadow`）、`components/shell/Sidebar.tsx` / `Topbar.tsx` / `StatusBar.tsx`、`ModuleWorkspaceLayout` / `ModuleModeIconRail`（28×28 图标按钮）、`ServerSidebar` / `ResourceRail`、dock tab（`--shell-dv-tab-bar-h` 常见为 `var(--topbar-h)`，部分样式 32px 回退）、`modules/terminal/CommandInput.tsx`（面板底部命令栏）、`shellAgent/ShellAgentOverlay.tsx`（卡片浮在终端上，不替换终端）。

| 官方界面特征（0.8.58） | 本轮原生是否实现 | 说明 |
| --- | --- | --- |
| 56px 活动栏（模块图标轨） | 已接近 | 保留 56px，仅终端 / 数据两个真实模块入口；无官方完整模块清单、用户菜单、插件、迷你应用 |
| 260px 连接 / 资源侧栏 | 部分 | 宽度对齐 `--resource-rail-w`；列表仍在。添加连接改为侧栏「添加」打开对话框，不再常驻裸表单。无官方主机分组编辑、搜索、右键菜单、跳板机 / 密钥表单 |
| 顶栏 44px | 部分 | 高度对齐；标题改为短模块名，去掉「实验版」长文案。无官方流量灯 / 窗口控件 / 全局搜索 |
| 紧凑 dock tabs（约 32–44px） | 部分 | tab 条改为 32px，活动项下划线式强调，去掉大圆角胶囊。无分屏、拖拽、溢出菜单 |
| 终端工具条 | 部分 | 仅保留连接 / 断开、直通\|命令栏、复制、粘贴、返回底部；去掉工具条上的 mock / IME 长说明和尺寸复读。无官方搜索、广播、路径面包屑 |
| 28px 状态栏 | 部分 | 高度对齐；**夹具 / mock / 非真实连接 / 基线 0.8.58 只集中在此栏右侧**。左侧仍是当前 tab 的连接与行列。无官方服务指示、面板切换 |
| 命令栏在面板底部 | 已保持 | 仅「命令栏」模式显示，内容区终端优先；本轮去掉命令栏上重复的停止 / 重试（改到浮卡）。无官方补全 / 历史弹出 |
| Shell Agent 浮在终端上，有上限 | 部分 | 思考 / 输出 / 确认改为终端上方浮动卡片，最大高度 200px，正文可滚动；确认区不再把终端挤到一角。命令、目标、同意 / 取消、高危二次确认仍可见，且不会自动批准，不会执行 `rm -rf`。无官方 markdown 块、按行拟合几何、线程时间线、卡片内编辑命令 |
| 添加主机为独立表单 / 对话框 | 部分 | 对话框保存 127.0.0.1 测试元数据（不含密码），默认未连接，拒绝登录非本进程夹具端口。不是官方完整 SSH 表单 |
| 测试 / fixture 信息不伪装成真实连接 | 已明确 | 状态栏固定「本地夹具 · 非真实连接 · 基线 0.8.58」；侧栏分组仍为「本地测试」；列表项带 127.0.0.1:端口 · 未连接 / 已连接 |

未达且本轮不做：WebView / xterm 伪装、0.8.59 对齐、真实 SSH / 生产钥匙串 / 外部 AI、IME、Windows、发布、官方 observing / autocontinue、卡片内改命令。

## 行为保留

PTY 写入、批准 / 取消 / 高危二次确认、tab 隔离、8b 粘贴路径（Ctrl+V / Ctrl+Shift+V / Shift+Insert、工具条「粘贴」、DEC 2004、不自动执行）均保留。Ctrl+C 仍始终给终端。未改正式产品，未接生产 22 端口。

## 自动回归（最小）

- `cargo +stable test -p omnipanel-native --offline`：12 passed / 0 failed（2026-11-12 10:26:21 +0800）
- 隔离 `--self-test`：`OMNIPANEL_NATIVE_HOME=/tmp/omnipanel-native-self-test-round9`，EXIT 0（2026-11-12 10:27:03 +0800），含既有 `official-multi-step-second-proposal-ok official-multi-step-cancel-no-write-ok official-tab-isolation-ok official-pty-tool-result-ok terminal-paste-bracketed-ok terminal-paste-preserves-text-ok terminal-paste-no-auto-exec-ok` 等标志
- 官方 `~/.omnipd` mtime 仍为 2026-11-12 09:09:07.646 +0800（store 09:09:26.866），本进程未写
- **自动通过 ≠ GUI 视觉通过。** 本 binary 桌面尚未验收，不能标完全可用。

## 父做视觉验收的启动步骤（请勿与 094849 / 8b-101904 混用结论）

隔离主目录，不要写官方 `~/.omnipd`：

```bash
export OMNIPANEL_NATIVE_HOME="$HOME/.omnipd-native"
# 或一次性：OMNIPANEL_NATIVE_HOME=/tmp/omnipanel-native-gui-round9
/workspace/omnipanel-native-mvp/dist/omnipanel-native-round9-102623
```

请截图并判断是否仍像旧测试面板，至少看：

1. 启动后内容区是否以终端为主，左侧活动栏 + 连接列表，添加连接不是常驻裸表单。
2. 点侧栏「添加」是否弹出对话框（说明这是测试 loopback、默认未连接）；取消可关闭；添加后列表出现且仍显示未连接，不能看起来像已登录的真实主机。
3. 状态栏是否集中标明「本地夹具 · 非真实连接 · 基线 0.8.58」，顶栏 / 工具条不再堆 mock 长文案。
4. Tab 与工具条是否更紧凑、层次清楚（连接、直通/命令栏、复制、粘贴）。
5. 命令栏模式下发送「请连续执行两条夹具命令」：确认卡片应浮在终端上且有高度上限，终端仍可见；命令 / 目标 / 同意 / 取消清楚；取消不执行；批准后仍走原 PTY。高危夹具 echo 仍要二次确认。
6. 8b 粘贴快捷键与「粘贴」按钮仍应可用，但本 binary 的粘贴 **尚未经桌面验收**，通过与否以本轮截图为准，不得直接沿用 8b 自动测结论。

若整体仍像夹具测试控制台，本轮不通过，即使自动测全绿。

## 桌面视觉验收：未通过（2026-11-12 10:30–10:33，中国标准时间）

父根据实拍判定 **视觉不通过**，不得写成已达到产品体验或 Tauri 日用壳。截图在 `/workspace/verify-shots/round9/`（注意：不是项目内 `omnipanel-native-mvp/verify-shots`）：至少 `02-add-connection-dialog.webp`、`03-connected-terminal.webp`、`04-ai-pending.webp`、`07-database-select.webp`（同目录还有 01/05/06）。画面为 1920×1200 物理像素，对应用户所说 1280×800 逻辑屏幕（约 1.5×）。

已发生的改善（仍不够）：添加连接不再是侧栏常驻裸表单；AI 卡约 134px 高且未与终端重叠。

未达与缺陷：

- **字过小**：主体看起来像 8–10px。根因不是官方 token 写成了 8px（theme 里正文仍是 13/12/11），而是 GPUI 在该桌面按 **scale_factor=1.0** 绘制。实拍中对话框宽约 360 物理像素（源码 `.w(px(360))`），在 1.5× 屏上等于约 240 逻辑像素，与「dialog 仅 240px」一致；活动栏 56 物理像素同理偏窄。导航标签还手写了 `9px`。不能把视觉未达写成「已经对齐官方 13px」。
- **对话框**：偏窄，字段没有清楚的「连接名称 / 主机 / 端口 / 用户名」标签，只露出默认值。
- **AI 卡仍像调试面板**：重复堆「夹具思考 / 官方编排 / omni_terminal_exec / IR/SSE / 不是真实模型」等技术句；确认按钮在，但观感不是产品确认卡。
- **粘贴未过**：直通下 Ctrl+Shift+V 与工具条「粘贴」仍未把系统剪贴板填入终端。不得把 8b/第九轮自动测写成 GUI 粘贴已过。
- **命令栏 Enter 未提交**：手动输入后按 Enter 没有出确认卡，要点「发送」。04 画面工具条为「命令栏」（不是直通）。
- **04 的提案**是 `echo 请连续执行两条夹具命令`，不是文档化多步的第一条夹具命令。需结合当时模式、剪贴板/焦点、是否丢字另行核对，**不把该报告直接当作可信的全量多步复现**，也不靠再加测试按钮来「修」。

以上结论只属于 `dist/omnipanel-native-round9-102623`（mtime 10:26:23.748，SHA256 `c4569881…`）。不能标完全可用。后续排版/粘贴修复见下一切片，不得回溯把第九轮改写成通过。
