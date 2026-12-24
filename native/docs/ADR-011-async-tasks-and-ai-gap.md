# ADR-011：共用 AsyncTask 与最小 AI 编排（诚实差距）

日期：2026-11-12（中国标准时间 / Asia/Shanghai）
状态：第五轮 `round5-ai-query-cancel` 与 5b `round5b-pty-busy-gate` 仍适用；第六轮 `round6-official-orchestrator` 提取官方 InternalOrchestrator（非整树链接），GUI 在 02:59:01.296 不是全过；第七轮 `round7-pty-tool-result` 修复 live OSC 退出码并把真实 PTY tool_result 绑回编排（04:25:01 GUI 部分通过，第二条提案失败）；第八轮 `round8-multi-step-confirm` 扫描全部 User 意图后可提议第二条且每步确认（09:48:49.491 GUI 部分通过，直通粘贴失败）；第八轮 b `round8b-terminal-paste` 补直通粘贴（10:19:04 仅自动测试已过，GUI 未验）；第九轮 `round9-workbench-chrome` 收束 workbench 呈现（10:26:23 随后桌面视觉未通过，不能标完全可用）；第十轮 `round10-readable-shell` 处理缩放/确认卡/粘贴分流（10:40:56 桌面部分通过：排版/命令栏/直通粘贴插入已过，自动 scale 与直通粘贴后 Enter 入 AI 未过，见 ROUND10）；第十一轮 `round11-paste-enter-route`（10:57:42，`dist/omnipanel-native-round11-105742`）桌面部分通过（直通中文 Enter 进 AI 等已过；top 粘贴后 Ctrl+C / `q` 退不出，见 ROUND11）；第十二轮 `round12-tui-ctrl-keys`（11:15:01，`dist/omnipanel-native-round12-111501`）修焦点与控制键送达，自检已过，GUI 须另验
基线：官方 0.8.58 只读对照。不声称已全对齐 0.8.59，不声称 AI 已完全可用。

## 决定

1. 终端 AI 流与数据库查询共用 `RequestId` / `CancelToken` / `DeliveryGate`（`task.rs`）。同一 tab 的新请求会取消并取代旧请求；关闭 tab 取消后台工作且丢弃晚到结果。切换 tab **不会**把事件写到新激活 tab；源 tab 未关闭则继续隔离更新。
2. 查询取消必须真正打断后台语句：提取的官方 `SqliteDriver` 每次调用新开连接且无 interrupt 钩子，因此可取消路径在同一夹具文件上使用 rusqlite `progress_handler` 与测试用 `native_slow` UDF。只读 / 单语句 / 页大小上限仍走门面包装。默认超时 30 秒，避免点「取消查询」后后台无界跑。
3. 终端两种官方模式（直通 `interactive`、命令栏 `external`）共用 UI 工作状态：输入 / 思考 / 流式输出 / 待确认 / 执行 / 完成 / 取消 / 失败。停止取消 provider 请求与消费流。失败可重试，逐 tab 隔离。执行预览仍须标明夹具会话/命令/风险，确认仍必需，不把模型文本自动塞进 PTY。
4. 官方 `omnipanel-ai` / 完整 Shell Agent **不**整树拉进本副本（避免 store/~/.omnipd/host/engines）。第六轮在独立副本提取 `InternalOrchestrator` + IR + `ToolExecutor`（`omnipanel-ai-core`），以本地 HTTP SSE/tool-call 夹具验证正式 `run_turn`；GUI mock 走该循环。差距必须写明，不得把夹具或提取写成「已链接整个官方 crate」或「AI 集成完成」。
5. OpenAI 兼容适配器增加**本地 HTTP 流式 fixture**（仅 127.0.0.1/localhost/::1，明确标注「不是真实模型」）及 SSE 分块 / done / 错误 / 取消合同测试。没有隔离密钥时不尝试真实云，不读正式配置/钥匙串，不购买。

## 相对官方 Shell Agent 仍未接入（具体差距）

- 未路径依赖整个官方 `omnipanel-ai` crate 或 `omnipanel-store`（已提取编排核心，见 `omnipanel-ai-core/ORIGIN.md`）。
- 无云厂商 registry / 真实模型调用。
- 无前端 Block / xterm 装饰，无 `omnipanel-agent-session`。
- 无官方前端意义上的 observing / autocontinue 续轮。第七轮起，成功路径 tool_result 在看到 OSC 133 D 时是有界的 fixture PTY 捕获（含退出码），不再使用成功 stub；取消/断连/超时/关 tab 不可记为成功。第八轮在明确的多步夹具请求下可再提议第二条命令，每步仍须确认、取消不写；仍不是完整官方 observing / autocontinue。
- 无确认卡内「编辑命令」。
- 本适配只执行 `omni_terminal_exec`；其它官方工具未执行。

## 不做什么

不读正式 `~/.omnipd` 或官方钥匙串；不连生产库/主机；不为演示购买或调用真实云；不把 4b / 第五轮 01:53:42 / 5b 02:27:28 / 第六轮 02:59:01 / 第七轮 04:25:01 / 第八轮 09:48:49 的结论混用。第五轮 01:53:42 桌面不是全过；5b 是定向通过不是全量；第六轮 02:59:01 桌面不是全过（退出码失败、stub 与 PTY 混淆、高危未全验）；第七轮 04:25:01 桌面部分通过（第二条提案失败）；第八轮 09:48:49 桌面部分通过（直通粘贴失败）；8b 10:19:04 仅自动测试已过、GUI 未验；第九轮 10:26:23 桌面视觉未通过（字过小、粘贴/Enter 未过，见 `/workspace/verify-shots/round9/`）；第十轮 10:40:56 桌面部分通过（自动 scale 未生效；直通粘贴后 Enter 未进 AI；07 卡下空白未虚报看见 echo）；第十一轮 10:57:42 桌面部分通过（直通中文 Enter 进 AI、底部卡 KEEP-VISIBLE、sleep Ctrl+C 已过；top 粘贴后退不出）；第十二轮 11:15:01 自检已过、GUI 未验。不能标完全可用。见 ROUND5 / ROUND5B / ROUND6 / ROUND7 / ROUND8 / ROUND8B / ROUND9 / ROUND10 / ROUND11 / ROUND12。
