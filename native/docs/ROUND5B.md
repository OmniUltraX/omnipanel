# 第五轮 b：PTY/夹具 busy 生命周期与主缓冲 TUI 保护

本轮是用户 t27u 授权下，针对第五轮 GUI **关键失败**的修复切片，不是把 01:53:42 写成全绿。工作目录仍是独立副本 `/workspace/omnipanel-native-mvp`。风格基线官方 0.8.58。不得声称 AI 已完全可用或已全对齐 0.8.59。IME 与真实云模型仍未测。

切片标识：`round5b-pty-busy-gate`。

对照副本（不得混用、不得覆盖）：

- 4b 桌面已通过：`dist/omnipanel-native-round4b-003242`，mtime **2026-11-12 00:32:42.676 +0800**
- 第五轮自动测试已过、GUI **不是全过**：`dist/omnipanel-native-round5-015342`，mtime **2026-11-12 01:53:42.328 +0800**
- 本修复保留副本：`dist/omnipanel-native-round5b-022728`，mtime **2026-11-12 02:27:28.676 +0800**（后续第六轮已替换 `target-rs199/debug/omnipanel-native`，5b 请用 dist 副本，不要与 02:59:01 混用）

第五轮 GUI 失败详情与截图见 `docs/ROUND5.md` 与 `verify-shots/round5/`。

## 根因

官方 0.8.58 `decidePassthroughEnter` 生产代码并不设置 `commandRunning`，而是用 `runStateStore.isCommandLive`，命令边界来自 shell integration **OSC 133**（`C` 命令开始 = Busy，`D` 结束，`A` 提示符就绪 = Idle）。官方也写明：`top` / `python` 等可能从不进 alternate screen，结束要以 OSC 133 D/A 为准，不能只靠 CSI 1049。

01:53:42 实现的失败点：

1. 夹具用 `/bin/sh`（本机是 dash），没有 `PROMPT_COMMAND` / `DEBUG` trap，发不出 OSC 133。
2. `command_live` 在直通 Enter 时置位，却在泵里用 `fixture_prompt_idle`（最后一行 `contains("mvp$")`）清除。`sleep 60` 几乎无输出，屏幕最后一行仍是 `mvp$ sleep 60`，被视为空闲，Busy 被立刻清掉。
3. 本机 procps `top` 在**主缓冲**绘制，不发 1049，`alt_screen` 始终为假。若 `command_live` 已被错误清除，自然语言 Enter 就会进 AI。

这不是「关掉全部 interactive 路由」能修的，也不是只改单测。

## 架构边界

- 直通 NL Enter **只**在可信提示符恢复之后（`ShellRunState::Idle`）才允许路由到 AI。
- `Unknown`（尚未见到可信提示符）和 `Busy`（命令/TUI，含主缓冲 top）**不自动 AI**。这是保守失败关闭，不是禁用 interactive。
- 夹具改为 `/bin/bash --noprofile --norc --rcfile <夹具钩子> -i`（GNU 长选项必须写在短选项 `-i` 前面，否则 bash 报 `--: invalid option`）。钩子是官方 `bash.sh` 的 **A/C/D 子集**，不 source `~/.bashrc`、不读正式树、不写用户历史。
- 有 OSC 133 时以标记为准；没有标记时用保守启发式：只有裸 `mvp$` 算可信空闲，`mvp$ sleep 60` 不算；主缓冲无提示符前缀的画面保持 Busy。
- 确认、tab 隔离、不自动把模型文本写入 PTY，维持不变。
- 本机 top 不使用 1049、paint 主缓冲：不能只靠 `alt_screen`。状态栏在 Busy 时显示「命令运行中」，未知时显示「提示符未知」，备用屏仍单独标注。

## 本轮已落地

- 新模块 `shell_run.rs`：`ShellPromptTracker` / `ShellRunState`，解析 OSC 133（含分片），以及启发式兜底。
- 直通 Enter 使用 `may_route_nl`（Idle + 最后一行仍是裸提示符或「提示符+当前输入」）。
- 真实夹具复现测试：live PTY 上 `sleep 2` 期间 NL 不得路由；本机 `top` 在 `!alt_screen` 时为 Busy、NL 不得路由；可信提示符恢复后 interactive 路由仍可用。top 退出优先 `q`，测试 PTY 若未吃到 `q` 则 Ctrl+C 作为可验证结束信号。
- 标明的 mock：GUI 用 `LabeledMockProvider::observable_gui()`（思考约 400ms，随后约 4 段文本、间隔约 350ms），事件增量送到 UI，使「流式输出」可被截图。始终先发「本地 mock 协议，不是真实模型」。不改变未配置 / OpenAI 兼容 / HTTP fixture 的真实 provider 语义。
- 确认与隔离路径未改。

## 明确未做 / 未验（桌面定向项除外）

- IME 未测。真实云模型未测。完整官方 Shell Agent 仍未接（下一窄切片处理编排复用，见后续 ROUND6）。
- **5b 未重跑 SQL。** 不得把第五轮 01:53:42 的查询/分页/UPDATE 拒绝验收嫁接成 5b 的全量验收。
- 两个实例正常关闭，进程退出；退出码未报告，不记为已测。
- 不得把第五轮 01:53:42 写成全绿，也不得把 5b 定向通过写成产品全量通过或 0.8.59 全对齐。

## 建议的最小针对性 GUI 复验

必须使用本切片 binary，核对其 **mtime 2026-11-12 02:27:28.676 +0800（中国标准时间）** 与 `--help` 中的 `round5b-pty-busy-gate`。不要用 01:53:42 或 00:32:42。本环境不代开 GUI。

启动示例：

```bash
OMNIPANEL_NATIVE_HOME=/tmp/omnipanel-native-gui-round5b \
  OMNIPANEL_NATIVE_AI_MOCK=1 \
  /workspace/omnipanel-native-mvp/dist/omnipanel-native-round5b-022728
```

1. 状态栏或 `--help` 见到 `round5b-pty-busy-gate`；mtime 不是 01:53:42。始终可见 mock 标签。连接夹具，等到不再显示「提示符未知」。
2. **关键回归（失败项）：** 直通模式下输入 `sleep 60` 并 Enter，状态应出现「命令运行中」。在 sleep 仍运行时输入自然语言（例如「帮我看一下磁盘」）再 Enter：**不得**进入待确认。若误入则取消、不要执行。Ctrl+C 结束 sleep，提示符回来且不再显示「命令运行中」之后，同一句自然语言 Enter **可以**进入 AI（interactive 仍可用）。
3. 再运行 `top`。本机 top 通常**没有**「备用屏」，是主缓冲。期间自然语言 Enter 同样不得进待确认。`q` 或 Ctrl+C 退出后，可信提示符下路由应恢复。
4. 空闲提示符下走一遍 mock：应先见「思考」，再能截到「流式输出」（约 1–2 秒分块），然后才是待确认。取消仍不写 PTY；同意只写当前夹具。未批准 echo 不执行。
5. 不必重跑第五轮已通过的查询/分页/UPDATE 拒绝，除非时间允许冒烟。结论只属于 02:27:28 这个 mtime。
6. IME 与真实云仍不标通过。上述 2–4 已在 2026-11-12 对 02:27:28.676 binary 定向通过（见下一节）；不要把该定向结果写成全量验收。

## 自动测试与构建（中国标准时间 / Asia/Shanghai）

- 工具链：`cargo +stable`（rustc **1.99.1**），`CARGO_TARGET_DIR=target-rs199`，`CARGO_INCREMENTAL=0`，`RUSTFLAGS=-C debuginfo=0`，`-j1`。须显式 `+stable`：本机默认 rustc 是 1.88.0，不能用来编这个 target 目录。
- 门面：`cargo +stable test -p omnipanel-app-services --offline -- --test-threads=1`，**58 通过 / 0 失败**（2026-11-12 02:20:41，含 live fixture sleep/top 复现与 mock 分块顺序）。
- 原生：`cargo +stable test -p omnipanel-native --offline`，**10 通过 / 0 失败**（2026-11-12 02:22:14，约 1m 15s，无 gpui 全量重编）。仅既有 unused 警告。
- 构建：`cargo +stable build -p omnipanel-native --offline`，**2026-11-12 02:27:28.676 +0800** 完成（dev profile 约 5m 00s，主要在链接）。
- 新 binary：`/workspace/omnipanel-native-mvp/target-rs199/debug/omnipanel-native`，mtime **2026-11-12 02:27:28.676 +0800**，194817288 字节，inode 1961101（nlink 2，与 deps 产物硬链接）。保留独立副本 `dist/omnipanel-native-round5b-022728`（同一 mtime/大小，inode 5876204，nlink 1，不是硬链接）。
- 4b / 第五轮保留副本 mtime 与大小未改。
- `--help` 打印 `Slice: round5b-pty-busy-gate (2026-11-12)`，基线 0.8.58。
- `--self-test`：2026-11-12 02:27:42–02:27:46 通过（`EXIT=0`），隔离目录 `/tmp/omnipanel-native-self-test-round5b`，`connections.json` 无 password。新标志：`pty-busy-sleep-no-ai-ok pty-busy-top-primary-no-ai-ok trusted-prompt-route-ok`。生产 `~/.omnipd` mtime 仍为 2026-11-11 00:43:57，未改。本环境未打开 GUI，未调用真实云，未安装 IME，未碰 production/Windows/发布。

**下列桌面定向结果只属于 02:27:28.676 这个 mtime。不要把第五轮写成全绿，也不要把 5b 定向通过写成全量验收。**

## 桌面定向验收（02:27:28.676，已通过这些定向项）

2026-11-12（中国标准时间）父任务对 `dist/omnipanel-native-round5b-022728`（mtime **2026-11-12 02:27:28.676 +0800**，切片 `round5b-pty-busy-gate`）做了**定向**桌面验收，**全部定向项通过**。截图 `verify-shots/round5b/`（共 17 张）。代表图：`17-mock-streaming-visible-chunk.webp`（流式可见分块），以及 `08-top-nl-no-ai.webp`、`13-mock-pending-confirmation.webp`、`14-mock-approved-output.webp`、`15-other-tab-unaffected.webp`。

已通过的定向项：

- `sleep` / `top` 前台运行时，自然语言 Enter **不**进入 AI；状态可见命令运行中。本机 `top` 为主缓冲，无备用屏依赖。
- Ctrl+C 后可信提示符恢复，同一句自然语言可以路由到 AI（interactive 仍可用）。
- 思考、真实可见的 mock 流式分块、待确认均已截图。始终标明本地 mock。
- 取消不执行；批准后 `echo MOCK-ROUND5B` 只在当前 fixture tab 输出，另一 tab 无串写。
- 两个实例正常关闭，进程退出。退出码未报告。

未纳入本轮 5b 结论（不得嫁接）：

- 未重跑 SQL（查询取消、分页、UPDATE 拒绝等仍只属于第五轮 01:53:42 的记录，不是 5b 全量验收）。
- IME、真实云、完整官方 Shell Agent、退出码显示：未验。

试验包：`dist/omnipanel-native-mvp-linux-experimental-round5b.tar.gz`（内含已测 5b binary、版本与启动说明）。不要与 23:23 的旧试验包或未经验收的更新 mtime 混用。
