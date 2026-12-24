# 第一轮：原生壳层对齐 Tauri（终端 + 数据库）

本文记录对照来源、本轮实现范围、自动测试与未覆盖项。这是独立副本 `/workspace/omnipanel-native-mvp` 的开发文档，不是正式发布说明。不要把本轮写成「全功能已对齐」或「IME 已通过」。

## 对照来源

- 用户授权读取、只读参考：`/workspace/omnipanel-docker-check/fixed`，必要时 `/workspace/omnipanel-linux`。
- 本机 `fixed` 检出的 `src-tauri/tauri.conf.json` 版本是 **0.8.58**。仓库内没有 0.8.59 的完整源码树。正式桌面 `v0.8.59` 的源码真值在用户 Windows 工作副本（commit `91ea8c63c0a0388c052635d9326ea79bb0112f6e`），本轮未读取、未写回。
- 0.8.59 相对 0.8.58 的发布说明是 leftover UI / workbench 修复（模块切换闪屏、数据库状态栏日志、SSH 历史标记过滤等），**没有改** `frontend/src/styles/tokens.css` 的暗色 token，也没有改侧栏终端/数据库图标路径。因此视觉基线取 0.8.58 的 tokens 与 shell 几何即可代表当前正式风格。
- 主要对照文件：
  - 色彩 / 字号 / 间距：`frontend/src/styles/tokens.css`，`plugins/theme-default/tokens.json`
  - 壳层几何：`--sidebar-w: 56px`，`--resource-rail-w: 260px`，`--topbar-h: 44px`，状态栏 `height: 28px`，窗口默认 1280×800、最小 800×600（`tauri.conf.json`）
  - 导航图标：`frontend/src/components/ui/icons/Icons.tsx`、`frontend/src/lib/sidebarNav.tsx`（24×24，stroke 1.8）
  - 产品图标：`src-tauri/icons/32x32.png`
  - 终端 / 数据库模块结构：`frontend/src/modules/terminal/*`、`frontend/src/modules/database/*`、`frontend/src/components/shell/{Sidebar,Topbar,StatusBar}.tsx`
  - 查询协议：`crates/omnipanel-db/src/lib.rs` 中 `QueryResult`、`DbDriver::{list_tables,preview,count,execute}`、`wrap_select_with_limit`（外层 `__omnipanel_wrap__`）
- 资产许可见 `crates/omnipanel-native/assets/LICENSE-ASSETS.txt`。产品与前端均为 MIT。未引入 Maple Mono 字体文件（token 中的 `--font-ui` / `--font-mono` 在原生侧回退到系统 UI / monospace）。未抄任何 GPL Zed 终端代码；VT 仍用 `alacritty_terminal` 0.26.0（Apache-2.0）。

## 本轮实现（可用切片）

1. **应用壳**：左侧 56px 图标导航（仅「终端」「数据库」两项，不用无功能按钮冒充完整产品）、资源侧栏 260px、工作区标签、上下文工具栏、28px 状态栏。官方暗色 token（`#201d1d` / `#1a1717` / `#007aff` 等）与同源 SVG/PNG 图标。
2. **终端页**：保留本进程 russh 本地夹具 SSH；连接/断开、会话状态、焦点、键盘路径沿用上轮已过测试的编码；根据绘制区域向 VT 与 PTY 发送 resize；状态栏显示 `列×行` 与备用屏标志。
3. **备用屏（top 退出留屏）**：VT 正确处理 `CSI ?1049h/l`。进入备用屏只显示备用内容，离开后恢复主缓冲，不会为了截图强行清屏。若真实 `top` 在当前 `TERM=xterm-256color` 下进入了备用屏，退出后应回到 shell 提示；若某环境的 `top` 直接写主缓冲，留屏可能是该 TUI 的正常行为，而不是绘制层强制清空能「修掉」的。
4. **数据库页**：夹具 SQLite 资源侧栏列出 `items`（100000 行）与 `meta`（20 行），表浏览走后端 `LIMIT/OFFSET` 分页；工具栏提供只读 `SELECT`/`WITH` 入口，写操作与多语句会被拒绝，错误显示在工作区/状态栏。结果形状对齐 `omnipanel-db::QueryResult`（`columns` / `rows` / `rows_affected`），分页包裹使用官方同款 `__omnipanel_wrap__`。
5. **隔离不变**：`~/.omnipd-native`（或 `$OMNIPANEL_NATIVE_HOME`），keyring 名 `omnipanel-native`，updater 关闭。不读正式 `~/.omnipd`，不接生产 SSH/数据库。

## 尚未复用 `omnipanel-db` crate

第一轮**没有**把官方 `omnipanel-db` 作为路径依赖编进本工作区。原因（实测评估，不是推脱）：

- 官方 crate 的 `default = ["host"]` 会拉 mysql / postgres / sqlite / sqlserver / qdrant / redis / mongodb 以及 `omnipanel-store`。
- 即便只开 `sqlite`，`Cargo.toml` 仍 `version.workspace = true`，并路径依赖官方工作区内的 `omnipanel-error`（与本副本已分叉的 error crate 不是同一套 workspace）。
- 在 rustc 1.99.1、本独立 workspace、且主机仅约数 GiB 可用内存、无 swap 的条件下，把整棵官方 DB 工作区编进来风险高，也超出「先做终端和数据可用切片」的范围。

**下一轮建议**：在独立副本中尝试 `omnipanel-db` 的 `sqlite` 精简适配（或抽取 `sqlite.rs` + `DbDriver` 的窄接口，不开启其它引擎），保持本轮已经对齐的 `list_tables` / `preview` / `execute_readonly` / `__omnipanel_wrap__` 门面，避免再平行扩张一套长期后端。

## 自动测试

- 原有夹具分页、取消、SSH echo、大小写、`q`、退格、`Ctrl+C`、方向/CR 等测试保留。
- 新增：表列表与 `preview` 偏移、只读 SELECT 与写语句拒绝、`wrap_select_with_limit` 形状、VT 备用屏进入/退出恢复主缓冲、VT resize 与 CUP 光标寻址、夹具 PTY `resize` 后 `stty size` 为 `12 40`。
- `omnipanel-native --self-test` 覆盖上述链路（无窗口）。

## 未覆盖 / 不要声称已完成

- IME / 系统输入法：未安装、未测。
- 官方全部模块（SSH 主机页、Docker、文件、云、AI 助手、命令面板、通知、工作区拖拽分栏等）未做；侧栏故意只放终端和数据。
- 终端真彩色/单元格样式、滚动历史、选区、搜索、多会话拆分未做。
- 数据库 schema 树、查询构建器、写操作、多引擎、生产连接编辑、单元格编辑未做。
- 未接入官方 `omnipanel-db` crate（见上）。
- Maple Mono 字体未打包。
- 桌面 GUI 验收由父任务执行，本轮实现者不驱动 GUI。
- 不承诺跨发行版二进制兼容；Linux 本机实验版。

## 启动与建议验收动作

```bash
# 无窗口
OMNIPANEL_NATIVE_HOME=/tmp/omnipanel-native-round1 \
  /workspace/omnipanel-native-mvp/target-rs199/debug/omnipanel-native --self-test

# 有桌面会话时
OMNIPANEL_NATIVE_HOME=/tmp/omnipanel-native-round1 \
  /workspace/omnipanel-native-mvp/scripts/run-omnipanel-native.sh
# 或直接运行二进制（二进制需已编出）
```

建议桌面核对：

1. 窗口约 1280×800，暗色壳：左图标栏、资源栏、顶栏、标签、工具栏、状态栏。只看到「终端」「数据库」导航。
2. 点「终端」，未连接时是空状态而不是假主机列表；「连接」后本地 SSH 可用。`echo MVP-SSH-OK`、`echo MVP-CASE-OK`（Shift 大写）、`top` 后 `q` / `Ctrl+C`。观察 `top` 退出后是否回到提示符；若回到提示符，说明备用屏路径正常。状态栏应出现列×行，窗口拉伸后 `stty size` 变化。
3. 点「数据库」，侧栏可切 `items` / `meta`，`items` 分页 1–50 / 100000 与下一页；运行只读 `SELECT` 出结果；`DELETE`/`INSERT` 应报错而不是改库。
4. 标签可在「本地终端」与表/查询结果之间切换；不要假设 IME 已通过。

## 下一轮建议（待父任务下达）

- 评估并尝试接入官方 `omnipanel-db` 的 sqlite 窄特征，去掉平行 rusqlite 细节（门面保持）。
- 终端单元格颜色、滚动与选区；若桌面复验 top 退出仍异常，针对实测 VT/绘制再修。
- 安全的本地测试连接编辑（仍不碰生产凭据）。
- 仅在用户要求且许可允许时考虑打包 UI 字体；不要擅自改主机输入法或键盘布局。
