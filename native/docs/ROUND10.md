# 第十轮：可读排版、确认卡与粘贴/回车路径

日期：2026-11-12（中国标准时间 / Asia/Shanghai）
切片：`round10-readable-shell`
基线：官方 0.8.58（**不是** 0.8.59 全量对齐，也不宣称完全可用或已达产品体验）
工作副本：`/workspace/omnipanel-native-mvp`

本切片是对第九轮桌面视觉未通过的收束，不是把第九轮改写成通过。第九轮结论见 `docs/ROUND9.md`「桌面视觉验收：未通过」。截图路径是 `/workspace/verify-shots/round9/`（不是项目内 verify-shots）。

## 产物

- 保留副本：`dist/omnipanel-native-round10-104056`（inode 556494，nlink 1，与 target / 102623 / 8b / 094849 不是同一 inode）
- 精确 mtime：**2026-11-12 10:40:56.380141458 +0800**
- 大小：197034504 字节
- SHA256：`bafdf68a83fc067281f706c91376538bffeb4f8aaafd056d388479fa620e4eca`
- `--help`：`Slice: round10-readable-shell (2026-11-12)`
- 身份旁路：`dist/omnipanel-native-round10-104056.IDENTITY`
- 编译：`cargo +stable` rustc 1.99.1（58cf8f9c3），`target-rs199`，`-j1`，`CARGO_INCREMENTAL=0`，`RUSTFLAGS="-C debuginfo=0"`。未执行 `rustup default`。
- 本阶段无新 tar。

对照保留：`dist/omnipanel-native-round9-102623`（视觉未通过）、`dist/omnipanel-native-round8b-101904`（粘贴自动测已过、GUI 未验）、`dist/omnipanel-native-round8-094849`。

## 第九轮实拍根因（已核对，不把 04 当全量复现）

- 截图 1920×1200，对应用户 1280×800 逻辑屏，约 1.5×。对话框源码 360 逻辑 px，实拍约 360 物理像素 = 约 240 逻辑像素。theme 里正文已是 13/12/11，但 GPUI 按 scale 1.0 画，看起来像 8–10px；导航标签还手写了 9px。
- GPUI X11 可用 `GPUI_X11_SCALE_FACTOR`（其次 Xft.dpi / RandR）。本轮在启动前若未设置，则尝试从该变量、`OMNIPANEL_NATIVE_SCALE`、`GDK_SCALE`、`QT_SCALE_FACTOR`、`xrdb` `Xft.dpi`、GNOME `gsettings` 探测并写入 `GPUI_X11_SCALE_FACTOR`。启动日志会打印探测结果，打开窗口后再打印 `window.scale_factor=`。探测失败时不会假装已经 1.5。
- 命令栏 Enter 原先没有订阅 `InputEvent::PressEnter`，只有「发送」会提交，与实拍一致。
- 「粘贴」在命令栏模式只写了一句状态、不写入命令栏；直通同步 `read_from_clipboard()` 在系统剪贴板为空或未就绪时也没有走 GPUI 的 async 回退。焦点不在终端时，快捷键可能进不到 TerminalView。这些都会表现为「没填入」。
- 画面 04 明确是命令栏，提案为 `echo 请连续执行两条夹具命令`，不是文档化多步第一条。需结合当时模式、剪贴板/焦点、是否丢字再核对，**不把该报告当作可信的全量多步复现**，本轮也不靠加测试按钮去「修」它。

## 本轮改动（源码已落盘；桌面结论见文末「部分通过」，不要停在「未验」）

1. **排版**：不把 token 人为加大来补偿错误缩放。正文 13、终端 14、边栏/标签 13、元信息 12；去掉 9px 导航字。官方 56/260/44/32/28 布局保持，随正确 scale 才可读。主题 `font_size` / `mono_font_size` 同步为 13 / 14。对话框改为 400 逻辑 px，字段标签为「连接名称 / 主机 / 端口 / 用户名」。主机固定显示 `127.0.0.1（仅测试，不可改为其它主机）`，不是通用 SSH 表单。
2. **AI 卡**：短状态（模式 · 工作状态）+ 命令代码块 + 目标 + 同意/取消（高危二次确认仍在）。夹具身份用一枚不消失的 badge（「本地夹具 · 非真实模型」或「本地夹具 · AI 未配置」）；状态栏仍集中「本地夹具 · 非真实连接 · 基线 0.8.58」。IR / `omni_terminal_exec` / 「夹具思考」等细节默认折叠到「详情」。不自动批准，不跑 `rm -rf`。
3. **粘贴与回车**：粘贴按当前模式分流——直通写入 PTY（仍遵守 bracketed paste，不把粘贴换行当 AI Enter）；命令栏插入底部输入，不写 PTY、不自动提交。系统剪贴板先同步读 CLIPBOARD，再尝试 PRIMARY，再 `read_from_clipboard_async`。命令栏 Enter 提交（Shift+Enter 不提交），与「发送」相同，仍走确认。集成测试覆盖模式分流、Enter 语义、debug 折叠与缩放解析，以及「写/读同一 GPUI 剪贴板 API 后得到原文」的路由；**这不能代替在真实桌面从 Chrome/系统剪贴板粘贴的验收**。焦点不对或 scale 仍为 1.0 时，不得声称已修好。

## 模式辨别与回车语义（验收时以工具条按钮为准）

| 工具条当前文案 | 内部 ID | 键与粘贴 | Enter |
| --- | --- | --- | --- |
| **直通** | `interactive` | 键进 PTY；Ctrl+V / Ctrl+Shift+V / Shift+Insert /「粘贴」→ 终端 | 由智能 Enter 门闩决定是否入 AI；busy/TUI 不入 AI |
| **命令栏** | `external` | 终端键不进 PTY；上述粘贴 → 底部命令栏（空则读系统剪贴板，不自动提交） | 底部输入框 Enter 或「发送」提交去确认，不自动执行。Shift+Enter 不提交 |

点工具条上的「直通」/「命令栏」可切换。不要只看确认卡标题，以工具条为准（第九轮 04 是命令栏）。

## 自动回归（最小）

- `cargo +stable test -p omnipanel-native --offline`：18 passed / 0 failed（2026-11-12 10:40:53 +0800），含 scale 解析、粘贴目标、命令栏 Enter、debug 折叠。
- 隔离 `--self-test`：`OMNIPANEL_NATIVE_HOME=/tmp/omnipanel-native-self-test-round10`，EXIT 0（10:41:35 +0800），含既有多步/取消/隔离/PTY/8b 粘贴编码标志。
- 官方 `~/.omnipd` 仍为 2026-11-12 09:09:07.646 +0800（store 09:09:26.866），本进程未写。
- **自动通过 ≠ GUI 通过。粘贴与字号必须以本 binary 的新截图为准。**

## 父做最小 GUI 复验（不要与 102623 / 8b / 094849 混用结论）

先看启动该命令的终端日志：应有 `omnipanel-native: display scale …` 和 `window.scale_factor=`。若 scale 仍是 1.0 而桌面是 1280×800@150%，先：

```bash
GPUI_X11_SCALE_FACTOR=1.5 OMNIPANEL_NATIVE_HOME=/tmp/omnipanel-native-gui-round10 \
  /workspace/omnipanel-native-mvp/dist/omnipanel-native-round10-104056
```

否则：

```bash
OMNIPANEL_NATIVE_HOME=/tmp/omnipanel-native-gui-round10 \
  /workspace/omnipanel-native-mvp/dist/omnipanel-native-round10-104056
```

mtime 必须是 **2026-11-12 10:40:56.380 +0800**，`--help` 见到 `round10-readable-shell`。

请截图判断（若字仍像 8–10px 或整体仍像调试面板，本轮仍不通过）：

1. 正文/终端是否约 13–14 逻辑 px，侧栏 12–14，对话框约 400 逻辑 px，且「连接名称 / 主机 / 端口 / 用户名」标签清楚；主机不是可乱填的通用 SSH。
2. 工具条能一眼看出当前是「直通」还是「命令栏」。
3. **命令栏**：在命令栏输入（或粘贴）「请连续执行两条夹具命令」，按 Enter（不要只靠发送）应出现确认卡；卡上是短状态、命令代码、目标、同意/取消；fixture 身份是一枚 badge，IR/调试细节默认折叠；取消不执行。不要预设 04 那种 `echo 请连续执行两条夹具命令` 一定会或一定不会再出现，按实际命令核对。
4. **直通**：连上夹具后，从系统剪贴板（例如从编辑器复制）用 Ctrl+Shift+V 和「粘贴」按钮，文本应出现在终端且不自动执行。若焦点在命令栏，应填入命令栏而不是声称已写入 PTY。
5. 粘贴失败时状态栏应说明剪贴板空/读取失败，而不是无声失败。

粘贴、字号、确认卡观感均未在本环境打开 GUI 验证。不能标完全可用，不能写已达 Tauri 产品体验。

## 桌面验收：部分通过（2026-11-12 约 10:44–10:46，中国标准时间 / Asia/Shanghai）

父进程已核对 `dist/omnipanel-native-round10-104056` 的 SHA256 `bafdf68a83fc067281f706c91376538bffeb4f8aaafd056d388479fa620e4eca` 与精确 mtime **2026-11-12 10:40:56.380141458 +0800**。截图在 `/workspace/verify-shots/round10/`（不是项目内路径）。**这是部分通过，不是全过，不能标完全可用，也不能把自动测试绿写成桌面绿。** 不要与 `094849` / `8b-101904` / `102623` 混用结论。

### 通过

- 显式 `GPUI_X11_SCALE_FACTOR=1.5` 后日志 `window.scale_factor=1.5`，字号可读。
- 带标签的 400 逻辑 px 对话框清楚（`02-dialog.webp`）。
- AI 确认卡结构清楚：短状态、命令代码、目标、同意/取消，夹具 badge，详情可折叠（`07-ai-second-pending.webp`）。
- 剪贴板首行是完整 11 个汉字「请连续执行两条夹具命令」，无 U+2060。
- 直通下 Ctrl+Shift+V 与工具栏「粘贴」都真正把该行插入 interactive PTY，且未自动执行（`08-ctrlshiftv-prompt-in-direct.webp`、`09-toolbar-paste-prompt-in-direct.webp`）。
- 命令栏粘贴只进底栏、不写 PTY、不自动提交（`05-commandbar-paste.webp`）。
- 命令栏 Enter 两步确认：第一条批准、第二条取消，通过（`06-ai-first-pending.webp`、`07-ai-second-pending.webp`）。
- `echo ROUND10_PTY_OK` 真实跑通（`10-harmless-pty-echo.webp`）。

### 未通过 / 必须如实写的缺口

1. **首次启动 scale 仍为 1.0。** 自动探测没有真正生效；只有显式 `GPUI_X11_SCALE_FACTOR=1.5` 才可读。不得声称自动探测已过。若必须 override，应在 launcher 内支持并写清文档，且不改系统显示设置。
2. **关键失败（直通）：** 粘贴完整中文提示后按 Enter，bash 把「请连续执行两条夹具命令」当 shell 命令执行，出现 `command not found`，退出码 127，**没有进入 AI**（`04-direct-enter-shell-failure.webp`）。RouteAi 分支里的 Ctrl+U（0x15）并未发出，说明 `handle_terminal_input` 把这次 Enter 判成了 `Passthrough`，把 `\r` 写进了 PTY。
3. **`07-ai-second-pending.webp` 卡下终端是一片空白**，而不是刚执行的第一条 echo 输出。没有在截图里看到 `MOCK-ROUND8-FIRST` 或相应 echo。状态栏有「上次退出码 0」，只说明此前有命令正常结束，**不能据此虚报看见了第一条输出。** 排查：确认卡以绝对定位叠在终端舞台顶部（`top: 8px`，最高 220px）。短命令的 prompt 与 echo 画在 32 行主缓冲的最上方几行，正好被不透明卡片挡住；视窗其余部分本来就是空的（内容从上往下排，不会自动沉底）。这是截图时输出不在可见区域（被卡片挡住），不是据此断言 PTY 历史被删掉。后续切片把卡改到舞台底部（命令栏上方），让顶部历史露出来。

### 为何旧自动测试绿、GUI 红

- `exercise_terminal_paste` 粘贴的是 shell 命令 `echo 请连续执行两条夹具命令`，然后**自己向 PTY 写 CR**，断言 bash 执行它且无 U+2060。它不调用 `decide_passthrough_enter` / `may_route_nl`，也不使用「请连续执行两条夹具命令」这条 AI 提示。
- `trusted-prompt-route-ok` 与 `prompt_plus_typed_line_still_routes_when_idle` 用的是手写 `plain = "mvp$ 帮我列出文件"` 且 `typed_line` 与之匹配，不是 bracketed paste 之后的真实 VT 快照，更不是 `typed_line` 为空、屏幕上已有粘贴文本的路径。
- 编码 / DEC 2004 单测同样不覆盖「粘贴 + Enter → RouteAi」。
- 因此自检可以全绿，而真实 GUI 在粘贴成功后按 Enter 仍把 CR 交给 bash。根因方向：`command_running = !may_route_nl(...)`。若 `typed_line` 在 Enter 时为空或与最后一行对不上，最后一行是 `mvp$ 请连续执行两条夹具命令`（不是光秃 `mvp$`），门闩返回 false，分类器直接 Passthrough。修复见第十一轮：在可信 Idle 提示下从屏幕恢复有效行，GUI 与活夹具测试走同一 `decide_passthrough_enter_at_pty`，RouteAi 仍先写 Ctrl+U；busy/TUI 仍不进 AI；多行粘贴仍不自动执行。

粘贴后的完整直通 AI 链、自动缩放、以及确认卡下终端历史是否可见，均不属于本 binary 的通过项。IME、真实云、官方 observing/autocontinue、卡内改命令、其它官方工具、Windows、生产 SSH、0.8.59 对齐仍未宣称。
