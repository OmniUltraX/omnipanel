# 第十一轮：直通粘贴后 Enter 路由到 AI

日期：2026-11-12（中国标准时间 / Asia/Shanghai）
切片：`round11-paste-enter-route`
基线：官方 0.8.58（**不是** 0.8.59 全量对齐，也不宣称完全可用或已达产品体验）
工作副本：`/workspace/omnipanel-native-mvp`

本切片是对第十轮桌面**部分通过**的收束，不是把第十轮改写成全过。第十轮结论见 `docs/ROUND10.md`「桌面验收：部分通过」。截图路径是 `/workspace/verify-shots/round10/`（不是项目内 verify-shots）。

## 产物

- 保留副本：`dist/omnipanel-native-round11-105742`（inode 556496，nlink 1，与 target / 104056 / 102623 / 8b / 094849 不是同一 inode）
- 精确 mtime：**2026-11-12 10:57:42.656674781 +0800**
- 大小：197146616 字节
- SHA256：`b7a79aa0fc1dc69f1dd1622c76b5abfe3e3a34c11dea7ebbc20efc3b171dc870`
- `--help`：`Slice: round11-paste-enter-route (2026-11-12)`
- 身份旁路：`dist/omnipanel-native-round11-105742.IDENTITY`
- 缩放旁路：仓库根与 `dist/gui-scale` 均为 `1.5`（launcher / 可执行文件旁的显式覆盖，**不是**自动探测已过）
- 编译：`cargo +stable` rustc 1.99.1（58cf8f9c3），`target-rs199`，`-j1`，`CARGO_INCREMENTAL=0`，`RUSTFLAGS="-C debuginfo=0"`。未执行 `rustup default`。
- 本阶段无新 tar。未打开 GUI。

对照保留：`dist/omnipanel-native-round10-104056`（桌面部分通过）、`dist/omnipanel-native-round9-102623`（视觉未通过）、`dist/omnipanel-native-round8b-101904`、`dist/omnipanel-native-round8-094849`。

## 第十轮实拍根因（已核对）

1. **直通粘贴后 Enter 未进 AI**（`04-direct-enter-shell-failure.webp`）：屏幕上已有完整「请连续执行两条夹具命令」，Enter 后 bash 报 `command not found`，退出码 127。`handle_terminal_input` 的 RouteAi 分支本来就会先写 Ctrl+U（0x15）再 `start_ai`；出现 command not found 说明这次 Enter 走了 **Passthrough**，把 `\r` 写进了 PTY。`command_running = !may_route_nl(alt, plain, typed_line)`：若 Enter 时 `typed_line` 为空或与最后一行对不上，最后一行是 `mvp$ 请连续执行两条夹具命令`（不是光秃 `mvp$`），门闩返回 false，分类器不再看这句中文。
2. **为何旧自动测试绿、GUI 红**：`exercise_terminal_paste` 粘贴的是 shell 命令 `echo 请连续执行两条夹具命令`，然后**自己向 PTY 写 CR**，只证明编码/CJK/不自动执行；它不调用 `decide_passthrough_enter`，也不使用 AI 提示原文。`trusted-prompt-route-ok` 用手写 `plain` 且 `typed_line` 匹配，不是 bracketed paste 之后的真实 VT 快照，更不是缓冲区为空、屏幕上已有粘贴文本的路径。编码单测同样不覆盖「粘贴 + Enter → RouteAi」。
3. **自动 scale 探测未生效**：首次启动 `window.scale_factor` 仍为 1.0；显式 `GPUI_X11_SCALE_FACTOR=1.5` 后才可读。Xft.dpi / GDK_SCALE / gsettings 在本桌面没有给出非 1 的值（或给出 1.0）。不得声称自动探测已过。本轮不改系统显示设置。
4. **`07-ai-second-pending.webp` 卡下终端一片空白**：截图里**没有**看见第一条 echo 或 `MOCK-ROUND8-FIRST`。状态栏「上次退出码 0」只说明此前有命令正常结束，不能据此虚报看见了输出。确认卡原先绝对定位在终端舞台顶部（最高 220px）。短命令的 prompt 与 echo 画在约 32 行主缓冲的最上方几行，正好被不透明卡片挡住；视窗其余部分本来就是空的（内容从上往下排）。这是截图时输出不在可见区域，不是断言 PTY 历史被删除。

## 本轮改动（源码已落盘，本 binary 的 GUI 未验）

1. **直通 Enter 与 GUI 共用** `decide_passthrough_enter_at_pty`：在可信 Idle、非备用屏时，用 `effective_typed_line` —— `typed_line` 能对上屏幕就用它；若缓冲区为空或只是空白/单元格填充不一致，则从最后一行 `mvp$ ` 之后恢复可见文本。RouteAi 仍先写 **Ctrl+U（0x15）** 清掉 shell 当前行，再 `start_ai`，避免 bash 执行这句中文。Busy / TUI / alt-screen 仍直接 Passthrough，绝不进 AI。多行粘贴仍走 DEC 2004，不自动执行、不把粘贴换行当 Enter。
2. **PTY 回显后**：若仍是 Idle 且 `typed_line` 为空，用屏幕可见行补回缓冲区，避免只靠 Enter 瞬间恢复。
3. **端到端活夹具测试** `exercise_paste_enter_routes_ai` / `live_fixture_paste_nl_prompt_enter_routes_ai`：真实 prompt 上粘贴「请连续执行两条夹具命令」（含尾部换行），对**真实 VT 快照**调用与 GUI 相同的决策（含 typed_line 为空的回归），必须 RouteAi；再写 Ctrl+U，断言不出现 `command not found`、回到光秃 `mvp$`；多行粘贴不自动跑第二行；`sleep` 期间 Busy 即使 typed 是该中文也不得 RouteAi。旧的 `exercise_terminal_paste` 仍只覆盖编码与「不自动执行」，注释已写明它不是 AI Enter 测试。
4. **确认卡改到终端舞台底部**（命令栏上方），让主缓冲顶部的短输出露出来。不新加调试按钮，不改架构。
5. **缩放**：`scripts/run-omnipanel-native.sh` 在未导出 scale 时读取 `$OMNIPANEL_NATIVE_HOME/gui-scale`、仓库/`dist/gui-scale`，否则默认 `GPUI_X11_SCALE_FACTOR=1.5`。二进制在桌面探测得到 1.0 或失败时，再读隔离目录或可执行文件旁的 `gui-scale`。这是 launcher/文件覆盖，不是自动探测已过。不改 gsettings / Xft.dpi。

可读 UI（13/14px、400px 标签对话框、紧凑 AI 卡结构、命令栏粘贴与 Enter）保持第十轮已通过的部分，不再加测试按钮。

## 自动回归（最小）

- `cargo +stable test -p omnipanel-app-services --offline`：含新单测 `empty_typed_line_recovers_visible_cjk_prompt_and_routes`、`busy_and_alt_screen_still_block_recovered_line`，以及活夹具 `live_fixture_paste_nl_prompt_enter_routes_ai`（2026-11-12 10:57:26 +0800，EXIT 0）。
- `cargo +stable test -p omnipanel-native --offline`：18 passed / 0 failed（10:57:42 +0800）。
- 隔离 `--self-test`：`OMNIPANEL_NATIVE_HOME=/tmp/omnipanel-native-self-test-round11`，EXIT 0（10:58:15 +0800），含 `terminal-paste-enter-routes-ai-ok` 以及既有多步/取消/隔离/PTY/粘贴编码/busy 门闩标志。
- 官方 `~/.omnipd` 仍为 2026-11-12 09:09:07.646 +0800（store 09:09:26.866），本进程未写。

**自动通过 ≠ GUI 通过。** 直通粘贴完整中文后按 Enter 是否进入确认卡，必须以本 binary 的新截图为准。

## 父做最小 GUI 复验（不要与 104056 / 102623 / 8b / 094849 混用结论）

本环境合适的 scale 是 **1.5**。不要依赖自动探测；请用 launcher（会保留 1.5，不改系统）：

```bash
OMNIPANEL_NATIVE_BIN=/workspace/omnipanel-native-mvp/dist/omnipanel-native-round11-105742 \
OMNIPANEL_NATIVE_HOME=/tmp/omnipanel-native-gui-round11 \
  /workspace/omnipanel-native-mvp/scripts/run-omnipanel-native.sh
```

若直接启动 binary，也必须带显式覆盖（或确保 `dist/gui-scale` 为 1.5 且能被读到）：

```bash
GPUI_X11_SCALE_FACTOR=1.5 \
OMNIPANEL_NATIVE_HOME=/tmp/omnipanel-native-gui-round11 \
  /workspace/omnipanel-native-mvp/dist/omnipanel-native-round11-105742
```

覆盖文件：把 `1.5` 写入 `$OMNIPANEL_NATIVE_HOME/gui-scale` 即可；不要改本机 gsettings / Xft.dpi。启动日志应有 `window.scale_factor=1.5`。mtime 必须是 **2026-11-12 10:57:42.656 +0800**，`--help` 见到 `round11-paste-enter-route`。

请截图判断（未在本环境打开 GUI，不得预写通过）：

1. 字号在 1.5 下仍然可读；对话框仍约 400 逻辑 px 且有「连接名称 / 主机 / 端口 / 用户名」标签。
2. **直通**：连上本地 SSH 夹具，工具条为「直通」。从系统剪贴板复制 `round8-gui-prompts.txt` 首行「请连续执行两条夹具命令」（可带行尾换行），用 Ctrl+Shift+V 和工具栏「粘贴」插入 PTY，**不要自动执行**。再按 Enter：应先清掉 shell 当前行（Ctrl+U 语义），进入 AI 确认卡，而不是 `command not found`。busy（如 `sleep 30`）或主缓冲 TUI 期间，同一句中文 Enter 仍不得进 AI。多行粘贴不得自动执行第二行。
3. 命令栏路径保持第十轮已过的行为：粘贴只进底栏；Enter 两步确认（第一批准、第二可取消）。
4. 批准第一条无害 echo 后，确认卡应在终端**下方**（命令栏上方），卡上方应能看见刚才的 PTY 输出，而不是整片空白。若输出仍在视窗外，请按实拍说明，不要虚报看见。

直通完整多步 AI 链、IME、真实云、官方 observing/autocontinue、卡内改命令、其它官方工具、Windows、生产 SSH、0.8.59 对齐仍未宣称。不能标完全可用。

## 桌面验收：部分通过（2026-11-12 约 11:03–11:07，中国标准时间 / Asia/Shanghai）

父进程已核对 `dist/omnipanel-native-round11-105742` 的 SHA256 `b7a79aa0fc1dc69f1dd1622c76b5abfe3e3a34c11dea7ebbc20efc3b171dc870` 与精确 mtime **2026-11-12 10:57:42.656674781 +0800**。启动日志 `window.scale_factor=1.5`（`/workspace/verify-shots/round11/scale-factor.log`）。截图在 `/workspace/verify-shots/round11/`。**这是部分通过，不是全过，不能标完全可用，也不能把自动测试绿写成桌面绿。** 不要与 104056 / 102623 / 8b / 094849 混用结论。

### 通过

- 直通：剪贴板完整中文「请连续执行两条夹具命令」后 Enter 进入 AI，不是 bash `command not found`（01、02）。
- 取消 / 逐条批准 / 真实 PTY 输出 / tab 隔离（06、07）通过。
- `KEEP-VISIBLE` 在底部确认卡出现后仍可见（03、04），不是第十轮 07 那种整片空白。
- `sleep 60` 期间粘贴中文再 Enter 不进 AI；Ctrl+C 回到提示符后路由恢复（04；随后状态栏「上次退出码 130」与 SIGINT 一致）。

### 未通过

- **`top` 期间粘贴中文再 Enter 不进 AI**（这一点本身正确，05 / 05a），但随后 **多次 Ctrl+C 和 `q` 都不能退出 top**，只能断开夹具并关闭。多行粘贴与命令栏回归因此未测。
- 证据（不要再用「top 没有 1049 所以帧残留」解释这次卡住）：
  - `05a-top-paste-no-ai.webp` 状态栏「命令运行中」，画面有 procps 的 **`Unknown command - try 'h' for help`**，说明这次粘贴的字节**确实送到了 top 的 stdin**（top 把它们当成了未知命令）。右上角「已粘贴」。
  - `08-top-ctrl-c-still-running.webp` 同一 PID **132639** 的 `top` 仍在列表中（与 05a 相同），进程还在跑。状态栏已不再写「命令运行中」，但画面仍是 top 帧。底部仍有此前 AI 卡（「直通 · 取消」和「重试」）。
  - 事后在同一套夹具 PTY 上复现：粘贴同样会产生 `Unknown command`，这时只要把 `q`（或 0x03）**写进 PTY**，top 会退出、提示符恢复。本机直接 PTY 与 russh 夹具都是如此。因此根因不是 paste 协议把 top 卡死，也不是前台进程组收不到 SIGINT，而是 **GUI 里随后的 `q` / Ctrl+C 没有像 sleep 那次一样真正写进 PTY**。
  - 最吻合的路径：点工具栏「粘贴」或底部确认卡按钮后，键盘焦点没有回到终端（或落在「重试」/工具条上），`TerminalView` 收不到 KeyDown，`handle_terminal_input` 不会写出 `q` / 0x03。sleep 那次 Ctrl+C 能成功，说明同一会话的 SIGINT/进程组是好的，差别在按键是否送达。
- 命令栏与多行粘贴本轮 GUI 未测，不得写过。

修复见第十二轮：粘贴/确认/切 tab 后把焦点还给直通终端；工具条与确认卡按钮不截留 Ctrl+C / `q`；窗口级回退把未聚焦在输入框时的控制键写入 PTY；TUI 下多行剪贴板在无 bracketed 时把换行摊成空格，避免 TUI 退出后误执行。活夹具测试覆盖真实 `top` + 粘贴 + `q`/Ctrl+C，不只测 encoder。
