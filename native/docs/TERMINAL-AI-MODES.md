# 官方终端两种 AI 交互模式（0.8.58 只读调查）

来源：只读检出 `/workspace/omnipanel-docker-check/fixed`，产品版本 **0.8.58**（`src-tauri/tauri.conf.json`）。本检出无 `.git`。正式桌面 v0.8.59（commit `91ea8c63…`）未读取，不能把下面的名称或语义写成「已全对齐 0.8.59」。官方树未被修改。

这不是臆造的两种模式。用户说的「终端的两种 AI 交互模式」在官方代码和文案里对应 **终端输入模式（input mode）** 的两种取值，以及各自挂上的 AI 入环方式。

## 名称与内部 ID

| 界面名称（zh-CN） | 界面名称（en） | 内部 ID | 定义位置 |
| --- | --- | --- | --- |
| **直通** | Native / passthrough | `"interactive"` | `frontend/src/i18n/locales/zh-CN/terminal.ts` → `terminal.inputMode.native`；类型 `TerminalInputMode` / `TerminalDefaultInputMode` |
| **命令栏** | Command Bar | `"external"` | 同上 → `terminal.inputMode.commandBar` |

对照代码（`TerminalPaneView.tsx`）：

- `inputMode === "external"` 时按钮文案是「命令栏」，切换提示是「切换到原生直通模式（vim/top/ssh）」。
- 否则为「直通」，切换提示是「切换回 Command Bar」。
- 设置项「新终端默认模式」：`terminalDefaultInputMode`，默认 **`"interactive"`（直通）**。新建 Tab 后可在会话内随时切换（`settings.ts`：`defaultInputModeDesc`）。

不要把这两种模式叫成 Copilot、Chat、Ask、Agent 面板或其它产品名。官方另有「AI 助手」侧栏会话，那是第三套入口，不是终端这两种输入模式。

## 直通（`"interactive"`）里的 AI：直通智能 Enter / Shell Agent

设置键：`terminalPassthroughAiEnter`（文案「直通智能 Enter（Shell Agent）」，默认开启）。

语义（`settings.ts` `passthroughAiEnterDesc`，原文）：

> 在直通模式主提示符下，自然语言 Enter 进入「AI 输出 → 命令审核 → 真执行 → 续轮」循环；普通命令、vim、Ctrl+R 仍原生。

决策在 `modules/terminal/passthroughAi/decidePassthroughEnter.ts`，结果只有三种：

- `{ action: "passthrough" }`：Enter 原样交给 PTY。
- `{ action: "route_ai"; query }`：拦截 Enter，把自然语言交给 Shell Agent。
- `{ action: "approve_pending" }`：当前有待确认命令卡时，空行 Enter 表示同意（不依赖 NL 分流开关）。

门闩（不可拦截、必须直通 PTY）包括：alt-screen、reverse-i-search、用户正在打字、前台命令运行中（vim/top/apt 交互等）、Agent 正在向 PTY 写。设置关闭时全部直通。中文 IME 常使行缓冲 `reliable=false`，官方注释明确不能因此 fail-open 把 NL 送进壳。

是否像自然语言，走 `commandInputRouting.shouldRouteInputToAi`：CJK 开头（排除像路径/脚本的）、引号外中文或「帮我/看一下/…」意图短语、英文问句；常见 shell 动词（`ls`/`git`/`ssh`/…）不算 NL。`#`、`/agent `、`!!` 不入 AI。

入环后的状态机在 `modules/terminal/shellAgent/shellAgentStore.ts`，阶段名为：

`idle` → `streaming` → `awaiting_approval` → `executing` → `observing`（可续轮），以及 `awaiting_user_input`、`cancelled`。

确认语义（`terminal.shellAgent`）：提案文案是「准备执行以下命令：」「将在主机执行」；按钮「同意并执行」；高风险要「确认执行」二次确认；可「编辑命令」；「取消」停止。命令不得在未同意时执行。另有 `terminalShellAgentAutocontinue`（「Agent 自动续轮」）：执行结果回灌模型再提案；关闭后需再次输入自然语言才会在空闲时续聊。Esc 取消进行中的 Agent。

实现上，直通 Agent 的模型调用复用命令栏内联路径：`shellAgent/loop.ts` 调用 `warpInlineAi` 的 `submitInlineNaturalLanguage` / `submitInlineFollowUp` / `cancelInlineAiBlock`。可持久时间线走 Block（`blocksStore`），直通流内卡片是 xterm decoration，会随终端重建拆掉。

## 命令栏（`"external"`）里的 AI：终端内联 AI

命令栏是 Warp 式块状时间线 + 底栏 `CommandInput`，键不默认进 PTY。输入自然语言时走 `submitInlineNaturalLanguage`（`warpInlineAi.ts`），在会话里建 `kind: "ai"` 的 block，流式写入 `aiThread`。设置项「终端内联 AI 默认模型」是 `aiScenario` 之外的终端内联模型选择。

工具调用经 `inlineToolBridge`；待执行命令要确认，与直通共用「同意 / 拒绝 / 取消」语义，不能自动对生产或主机执行。停止：`cancelInlineAiBlock` → `commands.aiChatCancel` + 级联取消。失败/超时文案：`terminal.ai.stalled`、`retry`。交互式全屏程序可临时进入 live xterm（`enterFullTerminal`），结束后可自动回到命令栏（`autoReturnToCommandBar`）。

## 后端协议（供原生壳复用，而不是再造一套）

- 前端提交：`lib/ai/submitAiPrompt`、`cancelAiGeneration`。
- Tauri 命令（`src-tauri/src/commands/ai_chat.rs`）：`ai_chat_stream`、`ai_chat_cancel`、`ai_chat_tool_result`、`ai_list_backends`、`ai_list_sessions` 等。
- 领域 crate：`crates/omnipanel-ai`（`StreamEvent`、`ChatRequest`、`AiProvider`、编排与 redaction）。
- 模型配置在 `aiModelsStore`，密钥经 `commands.aiModelsResolveApiKey` 解析，磁盘配置会清理内存中的 api key；**原生壳不得从正式 `~/.omnipd` 或官方 keyring 服务名 `omnipanel` 偷拷凭据**。

## 本副本本轮怎么用这些名字

原生壳必须使用官方内部 ID（`interactive` / `external`）和中文名（直通 / 命令栏），以及 Shell Agent 阶段名、确认文案语义。本轮先落地模式切换入口、路由/确认状态机、未配置 provider 与带标注的本地 mock 协议测试；没有隔离的可安全使用的密钥时，真实云调用标为未验，不阻断终端和数据库。AI 生成的命令/SQL 不得自动执行。


## 第五轮原生壳对齐（仍非完整 Agent）

UI 工作状态（直通与命令栏共用，不是新的官方阶段名）：输入、思考、流式输出、待确认、执行、完成、取消、失败。官方 `ShellAgentPhase` 仍保留；完成/失败是原生展示层补充。

直通行路由已按 0.8.58 `decidePassthroughEnter` 再核对：确认卡空 Enter 优先于 `commandRunning`；alt-screen / 命令运行中不得把自然语言 Enter 送进 AI。官方生产用 shell integration OSC 133 与 `runStateStore.isCommandLive`，并注明 `top` 等可能不进备用屏。第五轮 01:53:42 仅用 `command_live` + `contains("mvp$")` + `alt_screen`，桌面在 `sleep` 与主缓冲 `top` 上失败。5b（`round5b-pty-busy-gate`）改为：夹具 bash 发出 OSC 133 A/C/D；`Unknown`/`Busy` 不自动 AI；只有可信裸提示符恢复后才路由。这不是禁用全部 interactive。详见 `docs/ROUND5B.md`。

编排是最小可扩展实现（`Orchestrator` + 带标注的 mock / 本地 HTTP SSE fixture）。完整官方 Shell Agent 仍未接入，具体差距见 `docs/ADR-011-async-tasks-and-ai-gap.md`。不能把 mock 提案或 HTTP fixture 称为真实模型或「AI 集成完成」。


## 原生壳当前实现（第十轮部分通过；第十一轮修直通 Enter）

原生工具条用「直通」/「命令栏」显示当前模式，与上表官方 ID 一致。命令栏 Enter 或「发送」提交并进入确认，不自动执行。粘贴按当前模式分流（直通→PTY，命令栏→底栏输入）。第十轮桌面已证实命令栏路径与直通粘贴插入，但直通粘贴完整中文后 Enter 被 bash 当成命令，没有进 AI。第十一轮让可信 Idle 提示下的该 Enter 走与 GUI 相同的 `decide_passthrough_enter_at_pty`（屏幕恢复 typed_line，RouteAi 先 Ctrl+U 清行）；busy/TUI 仍不进 AI；多行粘贴仍不自动执行。完整语义见 `docs/ROUND10.md` 与 `docs/ROUND11.md`。不得在新 binary 的 GUI 复验前声称直通粘贴+Enter 已修好。
