# 第八轮 b：直通终端剪贴板粘贴

日期：2026-11-12（中国标准时间 / Asia/Shanghai）
切片：`round8b-terminal-paste`
基线：官方 0.8.58（不是 0.8.59 全量对齐声明）
工作副本：`/workspace/omnipanel-native-mvp`（不写回官方树、不提交、不发版）

本切片只收束 094849 桌面发现的直通粘贴缺陷，不大扩展。第八轮命令栏多步等 GUI 结论只属于 `dist/omnipanel-native-round8-094849`（见 `docs/ROUND8.md`），不得套用到本 binary。

## 产物

- 保留副本：`dist/omnipanel-native-round8b-101904`（inode 556490，nlink 1，与 target 及 094849 不是同一 inode）
- 精确 mtime：**2026-11-12 10:19:04.964459240 +0800**
- 大小：196916368 字节
- SHA256：`8204d6f8506ca87fbd34ccd5eb8d424de5e65f84418fa17b2126466feb8d029c`
- `--help`：`Slice: round8b-terminal-paste (2026-11-12)`
- 编译：`cargo +stable`，rustc 1.99.1（58cf8f9c3），`target-rs199`，`-j1`，`CARGO_INCREMENTAL=0`，`RUSTFLAGS="-C debuginfo=0"`。未执行 `rustup default`。
- 身份旁路：`dist/omnipanel-native-round8b-101904.IDENTITY`

对照（不要混用）：`dist/omnipanel-native-round8-094849`，mtime **2026-11-12 09:48:49.491009913 +0800**，SHA256 `e5bc04ef4a087ce7868232e8b5d408eda5657a0e839ab6e47337b5e51e35d5aa`。该版桌面部分通过，但直通粘贴失败。

## 094849 上的缺陷与根因

截图 `verify-shots/round8/23-interactive-paste-noop.webp`。同一剪贴板可粘贴进命令栏，但直通 PTY：

- Ctrl+V / Ctrl+Shift+V 完全不插入文本；Ctrl+V 被写成 `^V`。
- 工具栏只有「复制选区」和 Ctrl+Shift+C 说明，没有粘贴入口。
- Shift+Insert 落入 `encode_keystroke`：`insert` 不是 named key，平台给出的 `key_char`（本机为 U+2060）被原样写入，出现 `bash: $'\u2060sleep': command not found`。未见有效 bracketed paste。
- 因此不能把 sleep 期间「空粘贴 + Enter」当成 busy 保护通过；直通完整 AI 链路在 094849 上仍未验。

官方 0.8.58 直通：Ctrl+V 读剪贴板并 `writeTerminalRaw`；默认快捷键也是 Mod+Shift+V。Ctrl+C 无选中时放行 SIGINT。本切片对齐该粘贴语义，**不改变**现有 Ctrl+C「始终给终端」的复制策略（复制仍只用 Ctrl+Shift+C），以免破坏中断。

## 修复

- 快捷键：Ctrl+V、Ctrl+Shift+V、Shift+Insert 均走粘贴，不再编码为 `^V` 或 U+2060。普通 Insert 发送 CSI `2~`，忽略 `key_char`。
- 可见入口：工具栏「粘贴」按钮；提示「粘贴: Ctrl+Shift+V / Ctrl+V / Shift+Insert，或点「粘贴」」。
- 遵守 DEC 2004：若 VT（alacritty_terminal）处于 `BRACKETED_PASTE`，粘贴字节包在 CSI 200~/201~ 中，换行不会自动执行，也不会被当成直通 Enter 去路由 AI。关闭该模式时按原文写入（CRLF/LF 规范为 CR），GUI 仍然不把这段粘贴里的 CR 当作 RouteAi。
- 保持剪贴板可见文本；编码器不插入 U+2060。嵌入的 CSI 201~ 会被改成非结束序列，避免提前结束括号。
- 粘贴后把可见文本追加到 `typed_line`，使直通输入缓冲与将回显到屏幕的内容一致。随后在可信空闲提示符下由用户按 NL Enter 才可能路由 AI；busy/TUI 门闩未改。
- 命令栏模式下点「粘贴」或在终端视图按粘贴键不会写入 PTY，并提示改在命令栏粘贴或切到直通（命令栏本身的粘贴在 094849 上已可用）。

未装输入法、未改键盘布局。本修复的自动测试通过 **不等于** IME 通过，也 **不等于** 本 binary 的桌面 GUI 已验收。

## 自动测试（已过，不是 GUI 验收）

- `omnipanel-app-services`：74 passed（含 paste 单测：括号包裹、保留 CJK、不插入 U+2060、多行在括号内、VT 跟踪 2004）。
- `omnipanel-ai-core`：11 passed。
- `omnipanel-native`：12 passed（含粘贴快捷键与 Insert 不吃 U+2060、Ctrl+C 仍为 0x03）。
- 隔离 `--self-test`（`OMNIPANEL_NATIVE_HOME=/tmp/omnipanel-native-self-test-round8b`，对保留副本，SELFTEST_EXIT:0），新增：
  `terminal-paste-bracketed-ok terminal-paste-preserves-text-ok terminal-paste-no-auto-exec-ok`
  以及既有多步/退出码/busy 门闩等标志。`data_root` 为该临时目录。live 夹具断言 bash 开启 DEC 2004，粘贴 `echo 请连续执行两条夹具命令` 先只出现在提示符行且不自动执行，随后单独写 CR 才回显输出并回到提示符，过程中无 U+2060。

官方 `~/.omnipd` 仍为恢复后的 09:09:07.646（store 09:09:26.866），本进程未改写。

## 最小 GUI 验收步骤（父任务桌面执行；本环境不打开 GUI）

只使用本副本：

```
OMNIPANEL_NATIVE_HOME=/tmp/omnipanel-native-gui-round8b \
  /workspace/omnipanel-native-mvp/dist/omnipanel-native-round8b-101904
```

先确认 `--help` 为 `round8b-terminal-paste`，mtime 为 **2026-11-12 10:19:04.964 +0800**（或 SHA256 与上文一致）。不要用 094849 做本切片结论。提示词仍用 `round8-gui-prompts.txt`，普通复制可用。

1. 切到**直通**，焦点在终端，可信空闲 `mvp$` 提示符。从提示词文件复制完整中文「请连续执行两条夹具命令」。分别试：**Ctrl+Shift+V**、**Ctrl+V**、工具栏「粘贴」、**Shift+Insert**。屏幕上应出现与剪贴板相同的中文，**没有** `^V`、**没有** U+2060 前缀；输入缓冲（随后 Enter 要路由的那一行）应与所见一致。
2. 粘贴后先不要 Enter：多行文本（若试两行）不得自动执行，也不得自动弹出 AI 待确认。
3. 仅当提示符可信空闲时按 NL Enter，才应路由到 AI（与命令栏同一套 `start_ai`）。busy（`sleep`）或主缓冲 `top` 期间，即使粘贴了中文再 Enter，也不得进 AI；Ctrl+C 仍须能中断。
4. 建议用同一条多步请求把直通完整链路补验完（第一步确认、真实回传、第二步 `echo MOCK-ROUND8-SECOND` 单独确认、取消不写）。
5. 命令栏模式：终端「粘贴」不应写入 PTY；命令栏输入框自身粘贴应仍可用。
6. 粘贴通过不等于 IME 通过。不要装输入法、不要改布局。不要跑 `rm -rf`。不要与 094849 或其他旧 mtime 混用结论。

IME、真实云、生产 SSH、0.8.59 全量对齐、完全可用：未测、不标通过。
