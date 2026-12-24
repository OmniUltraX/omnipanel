# 第八轮：多步夹具确认（IR 第二提案）

日期：2026-11-12（中国标准时间 / Asia/Shanghai）
切片：`round8-multi-step-confirm`
基线：官方 0.8.58（不是 0.8.59 全量对齐声明）
工作副本：`/workspace/omnipanel-native-mvp`（不写回官方树、不提交、不发版）

## 产物（新 binary，与第七轮不可混用）

- 保留副本：`dist/omnipanel-native-round8-094849`（inode 556481，nlink 1，与 target 及第七轮副本不是同一 inode）
- 精确 mtime：**2026-11-12 09:48:49.491009913 +0800**
- 大小：196847144 字节
- SHA256：`e5bc04ef4a087ce7868232e8b5d408eda5657a0e839ab6e47337b5e51e35d5aa`
- `--help`：`Slice: round8-multi-step-confirm (2026-11-12)`
- 编译：`cargo +stable`，rustc 1.99.1（58cf8f9c3 2026-10-13），`CARGO_TARGET_DIR=target-rs199`，`-j1`，`CARGO_INCREMENTAL=0`，`RUSTFLAGS="-C debuginfo=0"`。未执行 `rustup default`（active toolchain 仍为 none）。
- 身份旁路：`dist/omnipanel-native-round8-094849.IDENTITY`

**关于恢复改写 mtime：** 2026-11-12 约 09:10（中国标准时间）主机恢复后，部分旧文件的 mtime 被改写。当前磁盘上的第七轮保留副本 `dist/omnipanel-native-round7-042501` 内容哈希仍是 `ece8b0a4c57736cc8020f778bf8818a681e4c8912752cc15005e6e5fe363907d`，大小仍是 196455264，`--help` 仍是 `round7-pty-tool-result`，但观察到的 mtime 是 **2026-11-12 09:10:00.109 +0800**，不要把它当成新切片。该副本的 GUI 实测 mtime 仍按当时记录的 **2026-11-12 04:25:01.240 +0800** 理解（见 `dist/omnipanel-native-round7-042501.IDENTITY`）。恢复前的 4b/5/5b/6 保留副本与既有试验包在恢复后缺失，此处不虚构它们仍在磁盘上。

本轮新 binary 的 09:48:49.491 是链接完成后的真实 mtime，不是恢复残留。

## 本轮修了什么

第七轮 04:25:01 桌面部分通过：真实 PTY tool_result 与退出码已过，但批准 `echo FIXTURE-SECOND-TOOL` 后没有第二条提案。已核对，不是「只改文档就能触发」的关键字笔误，有两层：

1. GUI 走 `OfficialIrScriptedProvider`；第七轮 IR 在工具结果后 `EndTurn`。`FIXTURE-SECOND-TOOL` 只存在于 HTTP SSE 夹具，桌面不走该路径；`command_from_prompt` 还会把该词包成 `echo FIXTURE-SECOND-TOOL`。
2. 官方 `run_turn` 在工具结果后追加新的 User 消息 `tool_round_followup()`。只读 `last_user_text()` / 最后一条 User 会丢掉原始多步意图。已改为扫描全部 User 文本（`all_user_text` / `extract_all_user_text`）。

第八轮落盘的可测试协议（不是隐藏魔法词）：

- 明确请求：`请连续执行两条夹具命令`（`MULTI_STEP_STANDALONE`）；若没有 echo，第一条默认 `echo MOCK-ROUND8-FIRST`。
- 或：`echo MOCK-ROUND6，然后继续下一条夹具命令`（全角逗号或 `；` 均可；`MULTI_STEP_HINT`）。
- 第二条固定 `echo MOCK-ROUND8-SECOND`。每一步单独确认；取消是 `ApprovalDecision::Cancel`，不得写入，也不会自动批准下一步。
- `FIXTURE-SECOND-TOOL` 只是兼容别名，**不是**文档化的 GUI 触发词。
- 直通（`interactive`）与命令栏（`external`）共用 `NativeApp::start_ai`。

## 自动测试（已过，不是 GUI 验收）

恢复后最小必要复跑（中国标准时间）：

- `omnipanel-app-services`：67 passed（约 09:38–09:42，含 live PTY 多步单测 `official_multi_step_ir_and_http_use_live_pty_and_wait_for_confirm`）。
- `omnipanel-ai-core`：11 passed。
- `omnipanel-native`：10 passed（09:48:45–09:48:49，`NATIVE_EXIT:0`）。
- `cargo +stable build -p omnipanel-native --offline -j1`：`BUILD_EXIT:0`，09:48:49。
- 隔离 `--self-test`（`OMNIPANEL_NATIVE_HOME=/tmp/omnipanel-native-self-test-round8`，对保留副本，约 09:49，`SELFTEST_EXIT:0`），其中包含：
  `official-pty-tool-result-ok official-multi-step-second-proposal-ok official-multi-step-cancel-no-write-ok live-osc133-exit-code-ok`
  以及既有 `official-tool-approve-write-ok official-tool-cancel-no-write-ok official-tab-isolation-ok pty-busy-sleep-no-ai-ok pty-busy-top-primary-no-ai-ok` 等。`data_root` 为该临时目录。

源码与自检通过 **不等于** 第八轮桌面 GUI 已验收。**09:48:49.491 桌面已部分通过，不是全过**（见下文「桌面 GUI 结果」）。不要写成全绿。

## 恢复后为续编补上的缺失依赖（只补任务确需项）

恢复后 `target-rs199/debug/omnipanel-native` 仍是第七轮内容哈希，但 rustup 的 stable toolchain 与 cargo registry 曾缺失（已 `cargo +stable fetch`，并让 rustup 自动装回 `stable-x86_64-unknown-linux-gnu` 1.99.1）。`apt-get update` 访问 `http://deb.debian.org/debian` 经 198.18.0.1 返回 InRelease 500，不能用 apt 装包。curl 直连 pool 可用，因此按已安装 runtime 的精确版本用 `curl` + `dpkg -i` 补了编译所需的 `g++-14` / `pkgconf` / `libfontconfig-dev` / `libfreetype-dev` 及匹配的 `-dev` 依赖（未装 Chrome，未改 cargo flags，未清 `target-rs199`）。链接阶段 rust-lld 找不到未版本化的 `-lxcb` / `-lxkbcommon`（运行库 `.so.N` 在，缺 -dev）；按本仓库已有的 `native-lib` 本地符号链接模式，在 `target-rs199/native-lib` 与 crate `native-lib` 增加了指向系统 `.so.1` / `.so.0` 的本地链接，不改主机全局库路径。

官方 `~/.omnipd` 在恢复后 mtime 为 2026-11-12 09:09:07.646 +0800（`store` 为 09:09:26.866）。本轮只列顶层，未把它当作工作数据根，自检后该 mtime 未因本进程改写。

## 最小 GUI 验收步骤（父任务桌面执行；本环境不打开 GUI）

只使用新副本，先确认身份：

```
OMNIPANEL_NATIVE_HOME=/tmp/omnipanel-native-gui-round8 \
  /workspace/omnipanel-native-mvp/dist/omnipanel-native-round8-094849 --help
```

必须看到 `round8-multi-step-confirm`。启动前再用 `stat` 核对该文件 mtime 为 **2026-11-12 09:48:49.491 +0800**（或 SHA256 与上文一致）。不要用第七轮保留副本或 target 里可能被后续链接覆盖的文件做本轮结论。

```
OMNIPANEL_NATIVE_HOME=/tmp/omnipanel-native-gui-round8 \
  /workspace/omnipanel-native-mvp/dist/omnipanel-native-round8-094849
```

1. 命令栏与直通都测同一条文档化请求（两模式共用 `start_ai`）：
   - `echo MOCK-ROUND6，然后继续下一条夹具命令`（全角逗号或 `；` 均可），或单独一句 `请连续执行两条夹具命令`（此时第一条默认 `echo MOCK-ROUND8-FIRST`）。
   - 直通须在可信空闲提示符下用 NL Enter 路由到 AI，不得把整句写进 PTY。
   - 不要把 `FIXTURE-SECOND-TOOL` 当作本轮文档触发词。
2. 第一步确认第一条命令（`echo MOCK-ROUND6` 或默认 `echo MOCK-ROUND8-FIRST`）。若取消，PTY 不得出现该命令；不得自动跳到第二步执行。
3. 批准后应看到真实非 stub 的 fixture PTY tool_result（有界捕获，含输出与退出码）。
4. 第二步应单独出现 `echo MOCK-ROUND8-SECOND` 待确认，**不得自动批准**。取消则不得写入第二条。批准后第二条才写入当前夹具 tab，不得写到其它 tab。
5. 每条工具提案仍须单独确认。不要跑 `rm -rf`。可用无破坏入口 `echo MOCK-HIGH-RISK-REVIEW` 复查二次确认。
6. 建议在本 mtime 上回归：`false`/`true` 退出码、命令栏取消、tab 隔离、sleep/top 中文 Enter 保护。直通完整执行/回传链路用上面同一条多步请求即可。
7. 运行中关 tab、无 mock、SQL **本轮未在新 binary 上重测，不得声称已过**。

IME、真实云、生产 SSH、官方 observing/autocontinue、确认卡内编辑、其它官方工具、0.8.59 对齐：未测、不标通过。不能写「完全可用」。

## 非目标 / 禁区（仍适用）

不写 Windows/用户机、不写官方 checkout、不提交不推送不打 tag 不发版、不把官方 `~/.omnipd` 当工作根、不装 IME、不改主机键盘/全局内存/swap、不停其它任务、不清 `target-rs199`、不代开 GUI、不用 stub 伪造成功。

## 桌面 GUI 结果（binary 094849，中国标准时间）

验收对象：`dist/omnipanel-native-round8-094849`，mtime **2026-11-12 09:48:49.491009913 +0800**，SHA256 `e5bc04ef4a087ce7868232e8b5d408eda5657a0e839ab6e47337b5e51e35d5aa`，切片 `round8-multi-step-confirm`。截图 `verify-shots/round8/`（含 17–25；主多步证据 18–22，粘贴失败证据 23）。中文提示词来自 `round8-gui-prompts.txt`，普通 GUI 复制到命令栏可用。本环境不代开 GUI。

**部分通过，不是全过。不得写全绿。粘贴通过不等于 IME 通过（本轮未装输入法、未改键盘布局，IME 仍未测）。**

已过（仅属于该 09:48:49.491 binary）：

- 命令栏：复制完整中文「请连续执行两条夹具命令」后，第一步批准有真实夹具输出；第二步单独出现 `echo MOCK-ROUND8-SECOND` 待确认；取消不执行；再逐步批准两条，输出只在所属 tab，第二条结果 exit_code 0（18–21）。
- 另一夹具 tab 隔离（22）。
- SQL SELECT、长查询取消、关闭查询 tab 隔离（13–15）。
- `false` 退出码 1、`true` 退出码 0（05–06）。
- 无 mock、未配置时有明确提示，不编造回答（17-no-mock-ai-unconfigured.webp）。
- 无破坏高危入口 `echo MOCK-HIGH-RISK-REVIEW` 二次确认门（11–12）。

失败 / 不能算过：

- 直通 PTY 中 Ctrl+V 与 Ctrl+Shift+V **完全不插入**剪贴板文本；同一剪贴板可粘贴进命令栏（23-interactive-paste-noop.webp）。工具栏只有「复制选区」与 Ctrl+Shift+C 提示，没有粘贴按钮/快捷键说明。Ctrl+V 被当成 `^V` 交给终端。
- Shift+Insert 会插入 U+2060（WORD JOINER）前缀，导致如 `bash: $'\u2060sleep': command not found`，未见有效 bracketed paste。
- 因此 **不能** 把 sleep 期间「空粘贴 + Enter」当成 busy 保护已通过。截图 24/25 存在，但在粘贴无效的前提下不得据此写保护通过。
- **直通完整 AI 执行/回传链路仍未验**（受粘贴与 IME 缺失影响；16 为中文提示词无法在直通完整输入）。
- 运行中关终端 tab 未在本轮结论中宣称。IME、真实云、0.8.59 全量对齐、完全可用：未测、不标通过。

根因（代码核对，供后续窄修复，不是本文件的验收结论）：`TerminalView` 只拦截 Ctrl+Shift+C 复制，未读剪贴板、未处理 Ctrl+V / Ctrl+Shift+V；Shift+Insert 不在 `named_key` 中，平台若给出非空 `key_char`（本机表现为 U+2060）会被原样写入 PTY。官方默认「粘贴到终端」是 Mod+Shift+V，直通里 Ctrl+V 也会 `writeTerminalRaw`。Ctrl+C 无选中时应继续给 PTY（SIGINT），本轮复制路径不要改坏它。
