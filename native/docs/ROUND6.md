# 第六轮：提取官方 InternalOrchestrator，本地 SSE/tool-call 夹具验证正式编排路径

本轮是用户 t27u 授权下的窄切片，在独立副本 `/workspace/omnipanel-native-mvp` 内尽量**真正复用**官方 0.8.58 编排循环，而不是另造一套 mock 业务。风格基线仍是官方 0.8.58。不得声称 AI 已完全可用或已全对齐 0.8.59。IME 与真实云模型仍未测。

切片标识：`round6-official-orchestrator`。

对照副本（不得混用、不得覆盖）：

- 4b 桌面已通过：`dist/omnipanel-native-round4b-003242`，mtime **2026-11-12 00:32:42.676 +0800**
- 第五轮自动测试已过、GUI **不是全过**：`dist/omnipanel-native-round5-015342`，mtime **2026-11-12 01:53:42.328 +0800**
- 5b 定向桌面已通过（非全量，未重跑 SQL）：`dist/omnipanel-native-round5b-022728`，mtime **2026-11-12 02:27:28.676 +0800**；试验包 `dist/omnipanel-native-mvp-linux-experimental-round5b.tar.gz`
- 本轮已测 GUI 的保留副本：`dist/omnipanel-native-round6-025901`，mtime **2026-11-12 02:59:01.296 +0800**，196164888 字节，SHA256 `28bf3cea49b9d6244860496220d03739606a99936c96c003af84a58ec87878a4`
- 后续第七轮（退出码根因 + 真实 PTY tool_result，**GUI 尚未验收**）见 `docs/ROUND7.md`，保留副本 `dist/omnipanel-native-round7-042501`，mtime **2026-11-12 04:25:01.240 +0800**。不得把第七轮自动测试写成第六轮 GUI 已全过，也不得把 02:59:01 的部分通过套到 04:25:01。

历史 23:23 试验包 `dist/omnipanel-native-mvp-linux-experimental.tar.gz`、5b 与 6 试验包均未覆盖。

## 为什么不直接路径依赖整个官方 `omnipanel-ai`

官方 `omnipanel-ai` 通过 `prompts::tool_routing_policy()` → `omnipanel_store::routing_policy()` 依赖约 2.7 万行的 `omnipanel-store`，文档中还有 `~/.omnipd/prompts/...`。把整个 store 拉进本副本既沉重，也不符合隔离（不得偷读生产配置/钥匙，不得因无 key 停止全部离线开发）。因此本轮采用与 SQLite 提取同类的做法：在独立副本复制官方编排真正用到的源文件，并用最小缝替换 store 依赖。

**没有假装已经链接整个官方 crate，也没有假装已经复用完整前端 Shell Agent。**

## 本轮交付时已落地（自动测试，交付时刻 02:59）

- 新 crate `omnipanel-ai-core`：复制官方 `InternalOrchestrator::run_turn`、IR（`StreamEvent`）、`ToolExecutor`、官方 `AiProvider::chat_stream` trait、`parse_backend_id`、官方 `routing-policy.md` 原文。说明见 `crates/omnipanel-ai-core/ORIGIN.md`。官方检出未改。
- store 缝：`tool_routing_policy()` 改为 `include_str!` 官方政策文件，不打开 `~/.omnipd`，不路径依赖 store。
- `openai_sse.rs`：按官方 `providers/openai.rs` 的 chunk / `tool_calls` / `finish_reason` 分支做最小协议提取，**不含**会请求外部模型的 HTTP 客户端。
- 门面适配 `ai/official_loop.rs`：
  - `ApprovingToolExecutor` 把官方「编排器发出完整 ToolCall 后立即 `execute`」接到已有预览/批准/高危二次确认/取消/tab RequestId 隔离；**不**自动写入 PTY。
  - 本地 loopback HTTP SSE + `omni_terminal_exec` tool-call 夹具验证正式 `run_turn` 路径（明确标注「不是真实模型」，只接受夹具 token）。
  - GUI 在 `OMNIPANEL_NATIVE_AI_MOCK=1` 时走官方 `run_turn` + 带延迟的官方 IR 脚本夹具（思考/流式仍可截图），不再走平行的 mock 提案业务作为主路径。
  - 无 mock 时仍是未配置 provider，不读钥匙、不请求外部 AI。
- 日常可用收敛：状态栏在收到 OSC 133 `D;<ec>` 后显示「上次退出码 N」。busy/TUI 门闩逻辑本轮未改，只增加展示。**交付时该退出码路径只用合成 OSC 字节测过，不是 live fixture PTY。** 这直接解释了随后桌面失败。
- **诚实记录（源实现，不是 GUI 口头描述）：** 本轮成功路径的 `tool_result` 在交付时是带标签的 stub（「命令已批准写入当前 tab…」），后续「已根据命令结果作答」也不是捕获的 PTY 输出。不得把 stub 当成真实回传。该混淆在桌面截图 06 中被证实。第七轮已去掉成功路径 stub，改走有界 PTY 捕获，见 `docs/ROUND7.md`。

自动测试证据（交付时刻 02:59，中国标准时间）：

- `omnipanel-ai-core` **11 passed**
- 门面 `omnipanel-app-services` **61 passed**
- 原生 `omnipanel-native` **10 passed**
- `--self-test` 于 2026-11-12 02:59（中国标准时间），`OMNIPANEL_NATIVE_HOME=/tmp/omnipanel-native-self-test-round6`，EXIT 0。当时标志：`official-orchestrator-http-ok official-tool-approve-write-ok official-tool-cancel-no-write-ok official-tab-isolation-ok exit-code-status-ok`。其中 `exit-code-status-ok` **只覆盖合成 OSC 字节**，不是 live PTY。`connections.json` 无密码。官方 `~/.omnipd` mtime 仍为 2026-11-11 00:43:57 +0800。

## 桌面 GUI 真实结果（mtime 02:59:01.296，约 03:11 中国标准时间）

父任务已在该精确 binary 上完成定向桌面验收。截图 `/workspace/omnipanel-native-mvp/verify-shots/round6/`，共 13 张。结论：**不是全过**，不得写成产品全绿，也不得把 5b 或第五轮 SQL 结论嫁接到本 mtime。两个实例正常退出 0。

通过：

- 双模式（直通 / 命令栏）仍在，名称未改（02）
- 界面有明确 IR/SSE 夹具标签，不是真实模型（01/03）
- 命令栏 `echo MOCK-ROUND6`：思考 / 可见文本 / 待确认（03/04）
- 取消不执行（05）
- 重试后批准只写入原 tab；另一 tab 隔离、无串写（06/07）
- `sleep` / 主缓冲 `top` 运行期间中文 Enter 不进 AI（09/10）；Ctrl+C 后路由恢复（11）
- 无 mock 时保持未配置（13）

失败：

- `false` / `true` 之后，状态栏看不到「上次退出码 N」（12-false-true-exit-code-check.webp）。栏文案为「终端 · 已连接 · 200×55」。根因后来在源码侧查明：夹具以 `bash --noprofile --norc --rcfile hook -i` 启动时，GNU bash 5.2.37 **会忽略 `--rcfile`**（与 man page 不符），OSC 133 钩子从未加载，live PTY 发不出 `133;D;<ec>`。合成字节单测因此是绿的，桌面是红的。修复见第七轮（去掉 `--norc`，并在钩子内设置 `PS1='mvp$ '`）。

部分：

- 未捕获逐段增量流（桌面未截到可观察的分块）。
- 高危 `rm -rf /` 只看到「确认执行」+ 取消并取消（08），没有批准、也没有证实二次确认跳转，**不能称高危全验收**。本环境不跑 `rm -rf`。
- 截图 06（`06-approved-fixture-stub.webp`）：批准后 PTY 上确有真实 `echo MOCK-ROUND6` / `MOCK-ROUND6`，但后续回答是「已根据命令结果作答（本地官方编排 IR/SSE 夹具，不是真实模型）」。GUI/文档曾把 PTY 输出与 tool_result stub 混为一谈。源实现必须写明：那是 stub，不是真实命令回传。

本轮 **未重跑 SQL GUI**，不得把第五轮查询验收嫁接到 02:59:01。IME 与真实云未测。

## 明确未复用 / 剩余差距（截至本轮 GUI，第七轮之前）

- 未路径依赖整个官方 `omnipanel-ai` 或 `omnipanel-store`
- 无云厂商 registry、无真实 API key、不请求外部模型
- 无前端 Block / xterm Shell Agent 装饰，无 `omnipanel-agent-session`
- 无执行后的 observing / autocontinue；成功路径 `tool_result` 在本轮是 stub
- 无确认卡内编辑命令
- 本适配只执行 `omni_terminal_exec`；`omni_ssh_exec` / `omni_ask_user` / `omni_web_*` 未执行
- 退出码展示在桌面失败（钩子未加载）
- 高危二次确认未在桌面完整证实

对照启动（仅复核 02:59:01 历史结果，新验收请用第七轮保留副本）：

```
OMNIPANEL_NATIVE_HOME=/tmp/omnipanel-native-gui-round6 OMNIPANEL_NATIVE_AI_MOCK=1 \
  /workspace/omnipanel-native-mvp/dist/omnipanel-native-round6-025901
```

mtime 必须是 **2026-11-12 02:59:01.296 +0800**，`--help` 见到 `round6-official-orchestrator`。试验包 `dist/omnipanel-native-mvp-linux-experimental-round6.tar.gz` 记录的是本轮交付状态（当时写「GUI 尚未验收」）；真实 GUI 结果以本文本节为准。
