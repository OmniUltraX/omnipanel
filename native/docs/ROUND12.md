# 第十二轮：TUI 控制键送达与粘贴后焦点（2026-11-12）

切片：`round12-tui-ctrl-keys`。基线仍是官方 0.8.58，不是 0.8.59 全量对齐声明。工作只在独立副本 `/workspace/omnipanel-native-mvp`。不写回 Windows / 正式树，不碰官方 `~/.omnipd`，不连生产，不调外部 AI，不装 IME，不发布。

本轮先记录第十一轮桌面**部分通过、非全绿**（详见 `docs/ROUND11.md` 桌面验收节），再只收敛「top 里粘贴后 Ctrl+C / `q` 退不出」这一终端阻塞，不扩围。

## 第十一轮桌面结论（105742，约 11:03–11:07 +0800）

父进程已核对 `dist/omnipanel-native-round11-105742` 的 SHA256 `b7a79aa0fc1dc69f1dd1622c76b5abfe3e3a34c11dea7ebbc20efc3b171dc870` 与 mtime **2026-11-12 10:57:42.656674781 +0800**，`window.scale_factor=1.5`。截图 `/workspace/verify-shots/round11/`。

- **已过：** 直通剪贴板完整中文 Enter 进 AI（不是 bash 报错）；取消 / 逐条批准 / 真实 PTY / tab 隔离；`KEEP-VISIBLE` 在底部确认卡出现后仍可见；`sleep 60` 粘贴中文再 Enter 不进 AI，Ctrl+C 回提示符后路由恢复。
- **未过：** `top` 期间粘贴 Enter 虽不进 AI，但随后多次 Ctrl+C 和 `q` 都不能退出，只能断开夹具。多行粘贴与命令栏因此未测。

## 根因（不要再用「top 没有 1049 所以帧残留」）

证据说明输入曾经送达、进程当时还在跑，卡住的是**后续控制键没有写进 PTY**：

1. `05a-top-paste-no-ai.webp` 出现 procps 的 `Unknown command - try 'h' for help`，状态栏「命令运行中」，右上角「已粘贴」。这只能是 top 读到了粘贴字节并把它们当成未知命令，不是「画面残留」。
2. `08-top-ctrl-c-still-running.webp` 同一 PID **132639** 仍列在 top 进程表里（与 05a 相同），进程还在运行。断开夹具才能结束。
3. 同一会话里 `sleep 60` 能被 Ctrl+C 打断（退出码 130），说明夹具前台进程组 / SIGINT 通路本身是好的。
4. 事后在本机 Python PTY 与 GUI 同一套 russh 夹具上，粘贴同样会出现 `Unknown command`；这时只要把 `q`（必要时再写 0x03）**直接写入 PTY**，top 会退出、提示符恢复。活测试 `live_fixture_top_paste_then_q_and_ctrl_c` 在 11:12:09 +0800 已过（1.57s）；加上多行相位后于本轮编译再过。

因此不是 paste 协议把 top 卡死，也不是进程组收不到 SIGINT，更不是 1049 帧残留。最吻合的路径是：点工具栏「粘贴」或底部确认卡（截图 08 仍可见「直通 · 取消」和「重试」）后，键盘焦点没有回到终端，`TerminalView` 收不到 KeyDown，`handle_terminal_input` 不会写出 `q` / 0x03。sleep 那次 Ctrl+C 能成功，差别在按键是否送达，不在进程是否还活着。

## 本轮改动（保留第十一轮 Enter / 底部卡 / launcher 1.5）

- 粘贴、切换输入模式、滚动到底、复制、连接、确认卡的停止/重试/批准/确认高危/取消之后，调用 `restore_terminal_key_focus`：有对话框打开或当前不是终端页则不动；命令栏模式聚焦底栏；否则聚焦终端。
- 工具栏与确认卡按钮 `tab_stop(false)`，避免点击后截留 Ctrl+C / `q`。
- 根窗口 `on_key_down` 回退：若不在添加连接对话框 / 命令栏 / 查询框，且终端视图本身未聚焦，则用同一套 `encode_keystroke` → `handle_terminal_input` 把按键写入 PTY，再把焦点还回去，并 `stop_propagation`。这是为了按钮仍误持焦时，控制键也不会被吞。
- 命令栏模式：可打印键仍留在底栏，但若编码结果全是 0x03（Ctrl+C），先写入 PTY（SIGINT）再返回。
- TUI / busy 且未开 bracketed paste 时，多行剪贴板把换行摊成空格再写入，避免 TUI 退出后残留 CR 被 shell 执行。已开 DEC 2004 时仍走原 bracketed 编码。
- 自动化是真实夹具 `top` + 与 GUI 相同的粘贴编码 + `q` / 0x03，以及第二轮 top + 多行 `echo TUI_PASTE_MUST_NOT_RUN`，退出后断言 shell 没有执行该行。不只测 encoder。隔离 `--self-test` 新增 `terminal-top-paste-q-ctrl-c-ok`。

## 自动测试与产物

- 门面 `live_fixture_top_paste_then_q_and_ctrl_c` 通过（含多行相位）。
- 原生 crate 18 个测试通过。
- `scripts/build-native.sh` 于 11:15:01 +0800 完成。
- 独立副本 `dist/omnipanel-native-round12-111501`（inode 556499，nlink 1，不与 target 或第十一轮 inode 共享），197233640 字节，mtime **2026-11-12 11:15:01.086219775 +0800**，SHA256 `aea9f09538f338a689612f522c460048c8b087d195aabd3bb54a6b9e424bed2b`。`--help` 为 `Slice: round12-tui-ctrl-keys (2026-11-12)`。
- 隔离 `OMNIPANEL_NATIVE_HOME=/tmp/omnipanel-native-self-test-round12` 的 `--self-test` 于 **11:15:26 +0800** EXIT 0，含 `terminal-paste-enter-routes-ai-ok` 与 **`terminal-top-paste-q-ctrl-c-ok`**。
- 官方 `~/.omnipd` 仍为 **2026-11-12 09:09:07.646**，`store` 仍为 09:09:26.866。未改系统缩放 / 键盘 / IME。`dist/gui-scale` 仍为 `1.5`。

**自检通过不等于桌面通过。本 binary 的 GUI 尚未复验，不得把第十一轮部分通过或本轮自检写成桌面已过，不能标完全可用。**

## 桌面复验步骤（由父进程截图，本环境不打开 GUI）

启动（launcher 保留显式 scale 1.5，不是自动探测已过）：

```bash
OMNIPANEL_NATIVE_BIN=/workspace/omnipanel-native-mvp/dist/omnipanel-native-round12-111501 \
OMNIPANEL_NATIVE_HOME=/tmp/omnipanel-native-gui-round12 \
  /workspace/omnipanel-native-mvp/scripts/run-omnipanel-native.sh
```

先核对不同 binary：mtime 必须是 **2026-11-12 11:15:01.086 +0800**，`--help` 见到 `round12-tui-ctrl-keys`，日志 `window.scale_factor=1.5`。不要用 105742 / 104056。

建议顺序（先收敛本次卡住，再补第十一轮未测项）：

1. 连本地夹具，直通模式。
2. 运行 `top`。点工具栏「粘贴」，剪贴板为「请连续执行两条夹具命令」，再 Enter：不应进 AI；画面可以出现 `Unknown command - try 'h' for help`，这表示粘贴已送达。
3. **立刻按 `q`。** top 必须退出并回到 `mvp$ `。若 `q` 一次不够，再按 Ctrl+C，也应退出，而不是只能断开夹具。
4. 再跑一次 `top`，粘贴两行（第一行 `echo TUI_PASTE_MUST_NOT_RUN`，第二行任意），再 `q` 退出。回到提示符后，终端里不应出现该 echo 的执行输出。
5. 点「粘贴」/确认卡按钮/切换 tab 后，再按字母应进当前终端（命令栏模式下可打印键仍在底栏，但 Ctrl+C 仍应到 PTY）。
6. 回归：空闲提示符粘贴完整中文再 Enter 仍进 AI；`sleep 60` 粘贴 Enter 不进 AI，Ctrl+C 可打断。第十一轮因退不出 top 而未测的命令栏多步，本轮若 top 能退出则补测。

失败判据：粘贴后 `q` / Ctrl+C 仍退不出 top、只能断开；或按键被 AI / 全局动作吞掉；或 TUI 多行粘贴在退出后被 shell 执行。通过只能写在对本 binary 的实拍上。

未声称：IME、真实云、官方 observing / autocontinue、卡内编辑命令、其它官方工具、Windows、生产 SSH、0.8.59 全量对齐、自动 scale 探测已过、完全可用。
