# 第五轮：AI 工作状态 / 停止取消 / 失败重试 与 查询真正取消

本轮在用户 t27u 授权下继续独立副本 `/workspace/omnipanel-native-mvp`。第四轮 4b binary（**2026-11-12 00:32:42 +0800**，`round4b-mock-connstatus`）的桌面复验**已通过**（见 `docs/ROUND4.md`、截图 `verify-shots/round4b/`、保留副本 `dist/omnipanel-native-round4b-003242`）。本轮是新切片，必须用新 mtime / `round5-ai-query-cancel` 单独验收，**不要把 4b 结论套到新 binary，也不要用新源码编出的文件去覆盖正在对照的 4b 副本**。

风格基线仍是官方 0.8.58。不得写成 AI 已完全可用或已全对齐 0.8.59。IME 与真实云模型仍未测。

切片标识：`round5-ai-query-cancel`。

## 本轮已落地

### 共用任务生命周期

- `RequestId` / `CancelToken` / `TaskRegistry` / `DeliveryGate`：AI 流与查询共用。
- 关闭 tab：取消后台并丢弃晚到写回。切换 tab 不把结果涂到新激活 tab。
- 详见 `docs/ADR-011-async-tasks-and-ai-gap.md`。

### 两种官方终端 AI 模式

- 名称仍是官方 **直通** `interactive` / **命令栏** `external`，不另起名字。
- 原生 UI 显示工作状态：输入 / 思考 / 流式输出 / 待确认 / 执行 / 完成 / 取消 / 失败；忙碌时可「停止」，失败/取消后可「重试」。
- 直通自然语言 Enter：命令运行中（`command_live`，夹具提示符 `mvp$` 回来后清除）及 TUI/alt-screen 不误触发；官方确认卡空 Enter 仍可在非 TUI 时同意。
- 停止会取消 provider 请求与消费流；晚到事件不得写入已关 tab，也不得写入已切换的（非源）tab。
- 执行预览仍指明夹具会话/命令/风险；确认仍必需；不自动把模型文本塞进 PTY。
- 最小编排 `Orchestrator` 可扩展，但**完整官方 Shell Agent 未接**。差距见 ADR-011，不得称「AI 集成完成」。

### OpenAI 兼容适配器与本地 HTTP fixture

- 增加仅 loopback 的 SSE fixture，响应带 `X-Omnipanel-Fixture: local-http-stream-not-a-real-model`，文案标明「本地 HTTP 流式 fixture，不是真实模型」。
- 合同测试走真实本地 HTTP：SSE 分块、`data: [DONE]`、错误、中途取消。不是只直接调用 `MockProvider` 方法。
- 无隔离密钥时适配器不发起真实云调用，不读正式配置/钥匙串，不购买。

### 数据库查询取消

- UI「取消查询」取消的是后台执行，而不再是 UI 线程 `block_on` 占住后再打标。
- 维持只读 / 单语句 / 上限 / 分页；默认预览仍可走提取的官方 SqliteDriver。可取消路径在同一夹具文件上使用 progress_handler（官方 driver 无 interrupt 钩子，见 ADR-011）。
- 自动测试：中途取消打断慢语句、超时、关闭查询 tab 不回写。默认超时 30 秒。

## 明确未做 / 未验

- 本轮新 binary 的桌面 GUI：**未验**。4b 00:32:42 通过不能套用。
- IME 未测。
- 真实云模型未测（无隔离密钥，本轮不应尝试）。
- 完整 Shell Agent（续轮、编辑命令、工具桥、官方 `omnipanel-ai`）未接入。
- 不得宣称完全可用或已全对齐 0.8.59。

## 建议桌面验收（必须用本轮新 binary，核对 mtime 与 `slice=round5-ai-query-cancel`）

启动（由父任务验收，本环境不代开 GUI）。4b 对照请用 `dist/omnipanel-native-round4b-003242`，不要与本文件混用。

1. `--help` 或状态栏可见 `round5-ai-query-cancel`，mtime 不是 00:32:42。
2. 终端（两种模式都应能看到工作状态）：直通与命令栏切换后，状态条显示「输入 / 思考 / 流式输出 / 待确认 / 执行 / 完成 / 取消 / 失败」。默认仍为未配置提示，无未标注的假回答。
3. `OMNIPANEL_NATIVE_AI_MOCK=1`：必须始终可见「本地 mock 协议，不是真实模型」。在已连接夹具上请求例如「只生令: echo MOCK-ROUND5」：应先见思考/流式，再出现标明当前夹具会话的预览，**不要**自动写入 PTY。点「停止」后应变为「取消」，PTY 无该 echo；失败或取消后「重试」发起新请求（不串到其它 tab）。同意后仍只写当前夹具。直通下：先跑 `sleep 20` 或 `top` 时输入自然语言并 Enter，不得误入 AI。
4. 数据库：运行一条查询后工具栏出现「查询中…（可取消后台执行）」与「取消查询」；点取消后应变为已取消，而不是 UI 卡死直到查完才打标。打开一个查询 tab、在执行中关闭该 tab，结果不得写到其它 tab。只读 / 分页 / UPDATE 拒绝仍应成立。
5. 如时间允许冒烟 4b 已通过项（多 tab、连接状态、颜色/滚动），但结论只属于本 mtime。
6. IME 与真实云仍不标通过。

## 自动测试与构建（中国标准时间 / Asia/Shanghai）

- 既有 `cargo test -p omnipanel-native`（PID 2015331）**不是停滞**：日志持续推进至编完 `omnipanel-native`，于 **2026-11-12 01:50:30 +0800** 结束，`test result: ok. 10 passed; 0 failed`，`Finished test profile in 61m 38s`，进程已退出。后台结束等待（785567）已在 01:50:42 看到完成，未再另起 cargo、未改 flags。
- 门面：`cargo +stable test -p omnipanel-app-services -j1 --offline`，**49 通过 / 0 失败**（2026-11-12 00:48:42）。含 HTTP SSE 分块/done/错误/取消，以及查询取消中断、超时、关 tab 不回写。
- 原生：如上，**10 通过 / 0 失败**（01:50:30）。仅有既有 unused 警告，无编译失败。
- 构建：在确认测试已结束后，用**相同** `CARGO_TARGET_DIR=target-rs199`、`CARGO_INCREMENTAL=0`、`RUSTFLAGS=-C debuginfo=0`、`cargo +stable build -p omnipanel-native -j1 --offline`（未改 flags，未全量重编），**2026-11-12 01:53:42.328 +0800** 完成（约 7.25s）。
- 新 binary：`/workspace/omnipanel-native-mvp/target-rs199/debug/omnipanel-native`，mtime **2026-11-12 01:53:42.328 +0800**，194522592 字节（约 185.5M），切片 `round5-ai-query-cancel`。保留副本 `dist/omnipanel-native-round5-015342`（同一 mtime/大小）。
- 4b 对照副本未改：`dist/omnipanel-native-round4b-003242`，mtime 仍为 **2026-11-12 00:32:42.676 +0800**，183122784 字节。
- `--help` 打印 `Slice: round5-ai-query-cancel (2026-11-12)`，基线 0.8.58。
- `--self-test`：2026-11-12 01:53:55 通过（`SELFTEST_EXIT=0`），隔离目录 `/tmp/omnipanel-native-self-test-round5`，`connections.json` 无 password。新标志：`query-cancel-ok query-timeout-ok query-close-tab-no-writeback-ok ai-http-fixture-sse-ok ai-orchestrator-retry-ok`。生产 `~/.omnipd` mtime 仍为 2026-11-11 00:43:57，未改。本环境未打开 GUI，未调用真实云，未安装 IME。

**不要把本轮源码完成或自动测试写成 GUI 已验收。** 4b 桌面通过只覆盖 00:32:42。验收本版本必须核对此 mtime 与 `round5-ai-query-cancel`。


## 桌面验收（01:53:42.328，不是全过）

2026-11-12（中国标准时间）父任务对 `dist/omnipanel-native-round5-015342`（mtime **2026-11-12 01:53:42.328 +0800**，切片 `round5-ai-query-cancel`）做了桌面验收。截图在 `verify-shots/round5/`（20 张，关键失败见 `10-sleep-running-natural-language-enter-routed-to-ai.webp`、`09-top-natural-language-enter-routed-to-ai.webp`）。

**关键失败（两次均取消未执行，不是成功）：** interactive 直通在 `sleep 60` 运行时，自然语言 Enter 仍路由到 AI 并进入待确认；本机 `top`（主缓冲绘制、不用 CSI 1049）期间同样误路由。根因不是单测门闩写错，而是真实 PTY/夹具 busy 生命周期：`fixture_prompt_idle` 用 `contains("mvp$")`，把仍留在屏幕上的 `mvp$ sleep 60` 当成空闲，过早清除 `command_live`；本机 top 又不进 alt screen，只靠 `alt_screen` 挡不住。

**其它通过：** mock 标签、两模式待确认/取消/重试、未批准 echo 不执行、同意仅当前 fixture 执行、tab 隔离、长查询取消、执行中关 tab 不串写、SELECT/分页、UPDATE 拒绝、无 mock 未配置。看见思考但未捕获流式，流式暂未通过。正常关闭；无 mock 退出 0；mock 退出码未捕获。

**不要把第五轮写成全绿。** 修复见 `docs/ROUND5B.md`（新切片 `round5b-pty-busy-gate`，新 mtime，须单独验收，不得与 01:53:42 或 4b 00:32:42 混用）。
