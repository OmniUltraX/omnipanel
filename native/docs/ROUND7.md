# 第七轮：修复退出码展示，并把批准后的真实 PTY 输出/退出码绑回官方编排

本轮继续用户 t27u 授权，在独立副本 `/workspace/omnipanel-native-mvp` 内收敛第六轮桌面失败项：状态栏「上次退出码 N」在 live fixture 上看不到；以及成功路径 `tool_result` 是 stub、不得再冒充真实回传。风格基线仍是官方 0.8.58。不得声称 AI 已完全可用或已全对齐 0.8.59。IME、真实云模型、Windows、发版、正式数据均未动。本环境不打开 GUI。**04:25:01.240 桌面验收是部分通过，不是全过**，详见下文「桌面 GUI 真实结果」。

切片标识：`round7-pty-tool-result`。

对照副本（不得混用、不得覆盖）：

- 4b 桌面已通过：`dist/omnipanel-native-round4b-003242`，mtime **2026-11-12 00:32:42.676 +0800**
- 第五轮 GUI **不是全过**：`dist/omnipanel-native-round5-015342`，mtime **2026-11-12 01:53:42.328 +0800**
- 5b 定向桌面已通过（非全量，未重跑 SQL）：`dist/omnipanel-native-round5b-022728`，mtime **2026-11-12 02:27:28.676 +0800**
- 第六轮 GUI **不是全过**（退出码失败、stub 与 PTY 混淆、高危未全验）：`dist/omnipanel-native-round6-025901`，mtime **2026-11-12 02:59:01.296 +0800**。详见 `docs/ROUND6.md`。
- 本轮：`dist/omnipanel-native-round7-042501` 与当时的 `target-rs199/debug/omnipanel-native`，mtime **2026-11-12 04:25:01.240 +0800**，196455264 字节，inode 不同（dist nlink 1），SHA256 `ece8b0a4c57736cc8020f778bf8818a681e4c8912752cc15005e6e5fe363907d`。`--help` 显示 `Slice: round7-pty-tool-result (2026-11-12)`。

历史 23:23 / 5b / 6 试验包均未覆盖。本轮只新增试验包 `dist/omnipanel-native-mvp-linux-experimental-round7.tar.gz`。

## 退出码失败的根因与修复

第六轮桌面在 `false` / `true` 之后状态栏仍是「终端 · 已连接 · 200×55」，看不到「上次退出码 N」。自动测试里的 `exit-code-status-ok` 只用合成 `\x1b]133;D;1\x07` 喂给 tracker，因此是绿的。

live 诊断：同一夹具 PTY 在 `bash --noprofile --norc --rcfile hook -i` 下 `PROMPT_COMMAND` 为空，钩子函数不存在，OSC hits 为空。根因是 **GNU bash 5.2.37 在同时传入 `--norc` 与 `--rcfile` 时会忽略 rcfile**（与 man page 不符）。

修复（已进入本轮 binary）：

- 夹具改为 `bash --noprofile --rcfile <hook> -i`（去掉 `--norc`）。GNU 长选项仍必须放在 `-i` 之前。
- 钩子内设置并导出 `PS1='mvp$ '`。交互 bash 一旦真正加载 rcfile，会用默认 `\u@\h:\w` 覆盖环境里的 PS1；不在钩子里设置就会丢掉 `mvp$` 启发式。
- 仍不 source `~/.bashrc` 或 `/etc/bash.bashrc`。
- `exercise_fixture_busy_gate` / live `false` 测试现在断言真实 OSC `D;0` / `D;1` 与「上次退出码 N」。等待条件改为 Idle **并且** 可见 `mvp$`（OSC A 可能早于 PS1 绘制）。

## 真实 PTY tool_result 桥接（去掉成功路径 stub）

新增 `PtyExecBridge`（`pty_capture.rs`）：

- 批准 `omni_terminal_exec` 后，用可靠的 OSC 133 事件绑定到对应工具调用：首次 `133;C` 开始有界捕获，`133;D;<ec>` 结束并带上退出码。同一命令里第二次 DEBUG `C` 不得清空缓冲区。与 `D` 同一读窗口到达的输出会先写入再结束，避免丢最后一块。
- 成功只在 `CaptureOutcome::Finished`。取消 / 断连 / 超时 / 关 tab 返回明确失败文案，**不可伪造成功**，也不可写入其它 tab。
- 无 bridge 时拒绝，不再回退到「命令已批准写入…」stub。
- 上限 `PTY_CAPTURE_MAX_BYTES = 32 KiB`，默认等待 20s。捕获只留在进程内，或经 loopback HTTP 夹具消费；`assert_loopback_url` 拒绝非回环地址，**不向外部 provider 发送终端数据**。
- 回传正文头为 `fixture PTY 输出（本地夹具，不是真实模型，不是 stub）`，并含 `session` / `command` / `exit_code: N` / `--- output ---`。
- 本轮先只允许原夹具命令（`echo MOCK-ROUND6` 等）。脚本/HTTP 夹具在消费真实 tool 消息后作答「已消费工具结果…」并附上实际内容，而不再写「已根据命令结果作答」。
- 若提示含 `FIXTURE-SECOND-TOOL` 且已有恰好一条 tool 结果，夹具可再提出 `echo MOCK-ROUND7-SECOND`，**仍须第二次用户确认**，绝不自动执行后续命令。
- 高危二次确认用无破坏入口：`echo MOCK-HIGH-RISK-REVIEW` 会被标为危险（需二次确认），批准后只写这条 echo。`rm -rf` 即使二次确认也拒绝执行。不要在 GUI 里跑 `rm -rf /`。

## 本轮未声称完成的边界

若 live OSC `D` 未出现，桥接不得发明成功——这是拒绝/超时，不是 stub 成功。当前自动测试与 `--self-test` 已在本机 live fixture 上看到 `MOCK-ROUND6` 与 `exit_code: 0`。

仍未做、不得写成已完成：

- 未路径依赖整个官方 `omnipanel-ai` / `omnipanel-store`，无前端 Shell Agent 装饰，无官方意义上的 observing / autocontinue
- 无确认卡内编辑；其它官方工具（`omni_ssh_exec` 等）未执行
- 不向外部模型发终端数据；无真实云、无隔离密钥
- 未重跑 SQL GUI；不得嫁接第五轮查询结论
- 本轮 GUI 已在 04:25:01.240 定向验收，**部分通过，不是全过**（见下节）；不得把该部分通过套用到更新的 mtime，也不得套用 02:59:01 / 02:27:28
- 第六轮桌面「未捕获逐段增量流」仍待在本 mtime 上重看；HTTP/IR 夹具已把工具结果拆成可观察的标注分块，但那不是桌面截图证据

## 自动测试与自检

构建：`cargo +stable`（rustc 1.99.1），`CARGO_TARGET_DIR=/workspace/omnipanel-native-mvp/target-rs199`，`-j1`，`CARGO_INCREMENTAL=0`，`RUSTFLAGS="-C debuginfo=0"`。未改 flags，未触发 gpui 全量重编。官方 `~/.omnipd` mtime 仍为 2026-11-11 00:43:57 +0800。

- `omnipanel-ai-core` **11 passed**（2026-11-12 04:34，中国标准时间）
- 门面 `omnipanel-app-services` **65 passed**（含 live `false` 退出码、live sleep/top 门闩、`official_http_tool_loop_cancel_and_approve_isolation` 消费真实 `MOCK-ROUND6` / `exit_code: 0`、取消不写、tab 隔离、高危 review 不是 rm）
- 原生 `omnipanel-native` **10 passed**
- `--self-test` 于 2026-11-12 04:34（中国标准时间），使用保留副本 `dist/omnipanel-native-round7-042501`，`OMNIPANEL_NATIVE_HOME=/tmp/omnipanel-native-self-test-round7`，EXIT 0。新标志：`official-pty-tool-result-ok live-osc133-exit-code-ok`（另保留 `exit-code-status-ok` 合成路径与 `official-orchestrator-http-ok official-tool-approve-write-ok official-tool-cancel-no-write-ok official-tab-isolation-ok`）。`connections.json` 无密码。

## 最小 GUI 验收（父任务执行，本环境不打开 GUI）

请用保留副本，先核对 `--help` 为 `round7-pty-tool-result`，mtime 为 **2026-11-12 04:25:01.240 +0800**：

```
OMNIPANEL_NATIVE_HOME=/tmp/omnipanel-native-gui-round7 OMNIPANEL_NATIVE_AI_MOCK=1 \
  /workspace/omnipanel-native-mvp/dist/omnipanel-native-round7-042501
```

建议最小步骤：

1. 夹具 SSH 已连接。确认双模式（直通 / 命令栏）与「本地官方编排 IR/SSE 夹具，不是真实模型」标签仍在。
2. 在空闲提示符执行 `false` 再执行 `true`（或反过来）：状态栏应出现「上次退出码 1」然后「上次退出码 0」，不能再是只有「终端 · 已连接 · 列×行」。
3. 命令栏走 `echo MOCK-ROUND6`：思考 / 可见文本 / 待确认；**取消不执行**。
4. 再批准同一命令：PTY 应出现真实 `MOCK-ROUND6`；后续官方编排作答应消费 tool_result，可见头 `fixture PTY 输出（本地夹具，不是真实模型，不是 stub）`、`exit_code: 0` 与输出中的 `MOCK-ROUND6`。不得再出现「命令已批准写入」或旧 stub「已根据命令结果作答」。
5. 另开 tab 应保持隔离，不得被写入。取消 / 关 tab / 断连不得显示为成功执行。
6. 高危二次确认请用 `echo MOCK-HIGH-RISK-REVIEW`（或夹具把它标为危险的那条）：第一次「同意并执行」应进入二次确认，不得写入；第二次确认只写这条无破坏的 echo。不要输入或批准 `rm -rf /`。
7. 可选：观察流式分块是否可见；若提示 `FIXTURE-SECOND-TOOL`，第二条工具仍须再确认，不得自动执行。
8. 可选冒烟：`sleep` / 主缓冲 `top` 期间直通中文 Enter 仍不应进 AI，Ctrl+C 后路由恢复。5b/6 的通过不得直接套用到本 mtime，需单独确认。
9. 无 `OMNIPANEL_NATIVE_AI_MOCK` 启动时，AI 仍应提示未配置。不要把本轮写成 SQL 已重验、高危已凭第六轮截图全过、或产品全绿。IME 与真实云未测。

试验包见 `dist/omnipanel-native-mvp-linux-experimental-round7.tar.gz`（内含本轮已测 binary、版本与启动说明）。


## 桌面 GUI 真实结果（mtime 04:25:01.240，约 04:48–04:51，中国标准时间）

父任务已在该精确 binary 上完成定向桌面验收。截图 `/workspace/omnipanel-native-mvp/verify-shots/round7/`，共 18 张。主证据：`07-real-pty-result-and-exit-code.webp`。结论：**部分通过，不是全过**。不得写成产品全绿，不得把 02:59:01 / 02:27:28 或其他 mtime 的结论嫁接到本轮，也未重跑 SQL。所有窗口、进程与 fixture shell 已关闭、无残留；最终清理实例 exit 0。父任务说明原测试进程退出码未另作捕获记录；产品侧 `false`/`true` 退出码展示以截图 02/03 为准。

通过：

- 退出码：`false` 后状态栏「上次退出码 1」，`true` 后「上次退出码 0」（02/03）
- 命令栏：取消不执行（04/05）；批准后为**真实 PTY tool_result**，明确非 stub，含 `fixture PTY 输出（本地夹具，不是真实模型，不是 stub）`、`exit_code: 0` 与 `MOCK-ROUND6`（07）；分块流式可见（06）
- 高危无破坏入口 `echo MOCK-HIGH-RISK-REVIEW`：二次确认后只写该 echo（08/09）。未跑 `rm -rf`
- 另 tab 隔离（10/17）
- `sleep` / 主缓冲 `top` 期间中文 Enter 不进 AI，Ctrl+C 后提示符与路由恢复（13–16）

失败 / 未满足：

- 批准 `echo FIXTURE-SECOND-TOOL` 之后，**未出现**预期的 `echo MOCK-ROUND7-SECOND` 提案（11）。重复请求已取消、未执行（12）。不能称多轮后续工具链路已验收。
- **直通（interactive）完整执行/回传链路本轮未测**
- 运行中关 tab、无 mock、SQL 本轮未测

源码核对（不是猜测；对照截图 11/12 与源实现）：

- 桌面 `OMNIPANEL_NATIVE_AI_MOCK=1` 走 `spawn_gui_official_turn` → `OfficialIrScriptedProvider`（进程内 IR 脚本夹具）+ 官方 `run_turn`。该 provider 在看到 tool 结果后**只**输出「已消费工具结果…」并 `EndTurn`，**不会**再发出第二条 `omni_terminal_exec`。
- `FIXTURE-SECOND-TOOL` → `echo MOCK-ROUND7-SECOND` 只写在 loopback **HTTP SSE** 夹具（`http_fixture.rs`：`prompt.contains("FIXTURE-SECOND-TOOL") && tools.len() == 1`）。GUI 不走这条 HTTP 路径，所以按文档输入该关键词也不会出现第二条提案。命令栏把无 `echo` 的文本包成 `echo FIXTURE-SECOND-TOOL`（`command_from_prompt` 的回退），与截图 11 一致。
- 既有 `--self-test` / HTTP 合同测试覆盖的是单步 `echo MOCK-ROUND6` → 真实 PTY 回传，**没有**覆盖「真实结果之后再出第二条待确认提案」。因此这不是「文档写错了触发词、改文档即可」的问题，而是 GUI 所用 IR 夹具缺少多步续轮；不能只改文档、不改实现。

后续切片应在 **IR 与 HTTP 两条本地夹具**上做成可实测的多步协议：每步停等单独确认，取消后绝不执行，不得自动批准下一步；自动测试须用真实 fixture echo → 结果 → 第二条提案（不是纯合成字节）；两种 AI 模式共用同一执行/回传流程。触发请求应是可文档化的明文，避免再靠不明魔法关键词。见下一轮文档。
