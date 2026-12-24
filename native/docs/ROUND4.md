# 第四轮：共用壳 / 多 tab 独立会话 / 两种官方终端 AI 模式（第一实用切片）

本轮依据用户 t27u 授权，在第三轮 23:23 binary **桌面验收已通过**（见 `docs/ROUND3.md` 与 `verify-shots/round3/`）之后继续。仍只改独立副本 `/workspace/omnipanel-native-mvp`。不接生产，不读正式 `~/.omnipd` 或官方钥匙串，不安装 IME，不驱动 GUI。视觉与协议基线仍是官方检出 **0.8.58**；不声称已全对齐 0.8.59。本轮新 binary 的 mtime 必须与 23:23:05 区分，不能把第三轮 GUI 结果套到新版本。

切片标识：`round4-shell-multitab`（`omnipanel-native --help` / `--self-test` 会打印）。

官方两种终端 AI 交互模式的调查见 `docs/TERMINAL-AI-MODES.md`。架构决策见 `docs/ADR-010-native-shell.md`。验收矩阵见 `docs/ACCEPTANCE-MATRIX.md`。「完全可用」是目标，不是本轮已通过的口号。

## 本轮已落地

### 架构与共用组件

- 门面增加 `Workspace` / `TabId` / 每 tab 的终端或查询上下文，关闭不复用 id。
- `ConnectionStore`：内置「本地 SSH 夹具」「夹具 SQLite」，分组显示；可添加 **仅 loopback** 的测试 SSH 元数据，持久化到隔离目录 `connections.json`，**不写密码**。
- UI 抽出 `shell`（导航、连接栏条目、顶栏/标签行/状态栏、空/错误/加载状态）、`terminal_session`（每 tab 独立 VT + SSH）。
- `AppServices` 从单 SSH 槽改为会话表 `connect_fixture_ssh_session`；旧 `connect_fixture_ssh` 仍指向默认会话，兼容原测试。

### 终端与数据

- 「+」可开多个终端 tab，各有独立 PTY/VT；切换推送对应快照；关闭时断开并清理。
- 数据库表 tab 与查询 tab 保存各自 SQL/分页上下文。
- 第三轮颜色/滚动/选区/复制入口保留；需在**新 binary**上做 GUI 回归。

### AI（官方名称，不编造）

- 工具栏按钮文案为 **直通** / **命令栏**，内部 ID 为 `interactive` / `external`。
- 直通：在主缓冲对自然语言 Enter 走 `decidePassthroughEnter`（不把 vim/alt-screen 送进 AI；路由时发 Ctrl+U 清行，不自动执行）。
- 命令栏：底栏输入 +「发送」；按键不进 PTY。
- 确认卡片沿用「准备执行以下命令：」「将在主机执行」「同意并执行」/「取消」；高风险要二次「确认执行」。生成命令在未同意前不会写入 PTY。
- 默认 `UnconfiguredProvider`：无隔离密钥时明确提示，不编造回答，不读正式钥匙串。
- `OMNIPANEL_NATIVE_AI_MOCK=1` 才启用 **「本地 mock 协议，不是真实模型」** 的流式/提案测试。真实 OpenAI 兼容适配器已编译，无密钥时不会发起网络调用。
- 真实云调用：**未验**。

## 明确未做 / 未验

- 桌面 GUI（新 binary）未验；第三轮 23:23 通过不能套用。
- IME 未测。
- 完整 Shell Agent 续轮、编辑命令、官方 `omnipanel-ai` 全量编排未接入。
- 非 loopback / 生产 SSH 或生产库不会做。
- 不得宣称完全可用或已全对齐 0.8.59。

## 建议桌面验收（必须用本轮新 binary，核对 mtime 与 `slice=round4-shell-multitab`）

1. `--help` 或状态栏可见 `round4-shell-multitab`。冷启动仍只有一个「本地终端」标签。
2. 连接夹具后，用「+」再开一个终端 tab，分别 `echo SESSION-A` / `echo SESSION-B`，切换 tab 输出不应串台；关闭其中一个后另一个仍在。
3. 回归：颜色、`seq` 滚动与返回底部、选区复制、Ctrl+C 中断 sleep、top+q、items/meta 翻页、只读查询状态栏、UPDATE 拒绝。
4. 工具栏「直通」「命令栏」切换：命令栏时键不进 PTY，底栏可发送；默认为未配置提示，不得出现未标注的假 AI 回答。
5. 若以 `OMNIPANEL_NATIVE_AI_MOCK=1` 启动，界面必须写明「本地 mock 协议，不是真实模型」；提案需点「同意并执行」才会写入当前夹具，取消则不执行。
6. 连接树可添加 127.0.0.1 测试连接；`connections.json` 无 password。非夹具端口不会擅自登录。
7. IME 仍不标通过。

## 自动测试与构建（中国标准时间 / Asia/Shanghai）

- 门面：`cargo +stable test -p omnipanel-app-services -j1`，**33 通过 / 0 失败**（原 19 + 本轮 AI/连接/Workspace 等），约 2026-11-11 23:44。
- 原生：`cargo +stable test -p omnipanel-native -j1`，**10 通过 / 0 失败**，2026-11-11 23:48:14。
- 构建：`cargo +stable build -p omnipanel-native -j1`，rustc 1.99.1，`target-rs199`，**2026-11-12 00:02:28 +0800** 完成（约 14m07s）。二进制 `/workspace/omnipanel-native-mvp/target-rs199/debug/omnipanel-native`，mtime `2026-11-12 00:02:28.660 +0800`，182995320 字节（约 174.5M）。**不得把 23:23:05 第三轮 GUI 结果套到此文件。** 第三轮 23:23 产物仍可用 `dist/omnipanel-native-mvp-linux-experimental.tar.gz` 对照。
- `--help` 打印 `Slice: round4-shell-multitab (2026-11-11)`，基线 0.8.58。
- `--self-test`：2026-11-12 00:02:42 通过，输出含既有 `driver-sqlite-ok color-ok scroll-ok selection-ok` 以及本轮 `multi-session-ok connections-ok ai-unconfigured-ok ai-mock-labeled-ok`。隔离目录 `/tmp/omnipanel-native-self-test-round4`，其中 `connections.json` 无 password。生产 `~/.omnipd` mtime 仍为 2026-11-11 00:43:57，未改。
- 本环境未打开 GUI。第四轮桌面验收由父任务用 **00:02:28** 这一 binary 进行。


## 第四轮桌面验收（00:02:28 binary，不能写成全过）

父任务在 **2026-11-12 00:02:28 +0800**、切片 `round4-shell-multitab` 的二进制上做了 GUI 验收。截图 `verify-shots/round4/`。

**已通过：** 冷启动单 tab；两夹具 tab 分别 echo TAB-ONE / TAB-TWO 不串台；关掉一个后另一 tab 可 AFTER-CLOSE；颜色回归；seq 历史上滚 18 行并返回底部；Ctrl+C 中断 sleep；top + q 留末帧；items 翻页 / meta / 查询状态 items；UPDATE 拒绝；命令栏键不进 PTY；默认明确未配置且无假回答；取消 mock 后 PTY 未执行。IME 与真实模型未测。

**当时未过、本 4b 修补：**

1. `OMNIPANEL_NATIVE_AI_MOCK=1` 时，请求「只生令: echo MOCK-ROUND4」两次都被预览成 `ls -la`。原因是 mock 无视输入固定提案。已改为按请求识别 `echo`/所给文本；预览改为「将在当前夹具会话 {id}（…）执行：…」，不再写含糊的「将在主机执行」。同意后只把只读/无害命令写入提案所属的当前夹具会话；取消不写 PTY；高风险需二次确认且即使确认也不把破坏性命令写入 PTY。
2. 「添加 127.0.0.1」后条目显示 `127.0.0.1:22 · 已连接`，验收员并未对该条目发命令。原因是**状态误标**：连接树把当前活 tab（夹具已连接）的「已连接」套到所有条目，并不是真的向本机 22 发起了 SSH。添加本来就只写隔离 `connections.json` 元数据、不存密码、不调用 connect。现改为按「是否存在绑定到该连接 id 的已连接会话」单独显示；默认未连接。登录策略拒绝非本进程夹具端口（包括 22）。没有、也不会为演示去连本机 22。

00:02:28 这一版的 GUI **不能写成全过**。4b 修补后的新 binary 必须用新 mtime / `round4b-mock-connstatus` 重做下面的复验，不得套用 00:02:28 或 23:23 的结论。


## 4b 修补构建（中国标准时间 / Asia/Shanghai）

- 切片标识：`round4b-mock-connstatus`（`--help` / `--self-test` / 状态栏）。
- 门面：`cargo +stable test -p omnipanel-app-services -j1`，**37 通过 / 0 失败**（约 2026-11-12 00:25:40）。新增：echo 提案、取消不写 PTY、同意只写指定夹具会话、破坏性命令二次确认后仍不写入、添加 loopback 显示未连接且拒绝登录非夹具端口。
- 原生：`cargo +stable test -p omnipanel-native -j1`，**10 通过 / 0 失败**，约 00:29:31。
- 构建：`cargo +stable build -p omnipanel-native -j1`，rustc 1.99.1，`target-rs199`，**2026-11-12 00:32:42.676 +0800** 完成（约 3m08s）。二进制 183122784 字节（约 174.6M）。**不要把 00:02:28 或 23:23 的 GUI 结论套到此文件。**
- `--self-test`：2026-11-12 00:33:05 通过，新增标志 `ai-mock-echo-ok mock-cancel-no-pty-ok mock-approve-current-session-ok conn-status-unconnected-ok login-policy-ok`。隔离目录 `/tmp/omnipanel-native-self-test-round4b`，`connections.json` 无 password。生产 `~/.omnipd` mtime 仍为 2026-11-11 00:43:57。本环境未打开 GUI，也未连接本机 22。

## 建议桌面复验（必须用 00:32:42 binary / `round4b-mock-connstatus`）

1. `--help` 或状态栏见到 `round4b-mock-connstatus`，mtime 为 2026-11-12 00:32:42 +0800。
2. 连接夹具后点「添加 127.0.0.1」（默认端口 22）：新条目应为 `127.0.0.1:22 · 未连接`；夹具条目在已连接时可单独显示「已连接」。隔离 `connections.json` 无 password。不要对该 22 条目按「连接」去登真实 sshd；若误点「连接」，应拒绝登录非夹具端口，且进程未对 22 建连。
3. 以 `OMNIPANEL_NATIVE_AI_MOCK=1` 启动，在已连接的当前夹具会话请求「只生令: echo MOCK-ROUND4」：预览必须是 `echo MOCK-ROUND4`（不能再是固定 `ls -la`），并写明将在哪个当前夹具/会话执行，不得写「将在主机执行」。
4. 取消后 PTY 不得出现 MOCK-ROUND4。同意并执行后，仅当前夹具会话跑 `echo MOCK-ROUND4`，其它 tab 不串台。
5. 先前已通过的多 tab / 颜色 / 滚动 / Ctrl+C / top / 查询 / 未配置提示，如时间允许做一次冒烟，但不把 00:02:28 结果直接记到本版本。
6. IME 与真实模型仍不标通过。

## 4b 桌面复验（00:32:42 binary，已通过）

父任务在 **2026-11-12 00:32:42 +0800**、切片 `round4b-mock-connstatus` 的二进制上完成桌面复验，**本版通过**。截图 `verify-shots/round4b/`。保留副本：`dist/omnipanel-native-round4b-003242`（同一 mtime / 183122784 字节）。不要把本结果套到更新的 mtime，也不要把 00:02:28 写成全过。

**已通过：**

- 夹具已连接时，添加的 `127.0.0.1:22` 条目仍显示未连接（不是把夹具「已连接」套到该行）。
- `OMNIPANEL_NATIVE_AI_MOCK=1`：请求「只生令: echo MOCK-ROUND4」预览为 `echo MOCK-ROUND4`，并标明当前夹具会话（验收里为 tab-2），始终可见「本地 mock 协议，不是真实模型」。
- 取消后 PTY 无该 echo 输出。
- 「同意并执行」只在 tab-2 执行，另一 tab 未串台。
- 再次添加同一连接 ID 被拒绝「连接 ID 已存在」，属正确去重，不必当缺陷重开 GUI。

**仍未测 / 不得夸大：** IME；真实云模型；完整官方 Shell Agent；不得写成 AI 已完全可用或已全对齐 0.8.59。

## 下一轮建议顺序

1. ~~4b 桌面复验~~ 已通过（00:32:42 / `round4b-mock-connstatus`）。
2. 继续 t27u：两种 AI 模式的工作状态、停止取消/失败重试，以及数据库查询真正取消后台执行（见 `docs/ROUND5.md`）。新 binary 必须用新 mtime / 新切片标识单独验收。
3. 仅在用户醒来并明确提供隔离密钥后，再验真实 provider（仍禁止偷正式凭据、不开付费）。
