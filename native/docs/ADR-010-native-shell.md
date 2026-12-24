# ADR-010 原生壳共用组件与会话协议（独立副本）

- 状态：本副本已开始落地（第四轮切片），不是全产品替换门槛。
- 日期：2026-11-11（中国标准时间）
- 基线：官方 0.8.58 只读对照；不声称已全对齐 0.8.59。

## 决策

1. **壳层组件按真实职责拆分，不为抽象而泛化。** 原生 UI 抽出 `ApplicationShell`、`Sidebar` / `ConnectionTree`、`WorkspaceTabs`（`TabId` + 活标签）、工具栏、状态栏、错误/加载/空状态。视觉 token 与图标仍来自既有 `theme` / `icons`（0.8.58）。`app.rs` 只做组合与会话编排，避免继续堆巨型 render。
2. **服务层与 UI 解耦。** 终端 / 数据库 / AI 共用门面里的 `TabId`、`SessionId`、连接记录、取消令牌与错误类型。UI 不直接持有 rusqlite / russh / 模型密钥。
3. **多 tab 是真实独立会话，不是同一 PTY 的别名。** 每个终端 tab 有自己的 `VtTerminal` 与可选 `SshLink`；关闭时断开并清理。数据库 tab 保存自己的表或查询上下文。切换活标签时状态栏与工具栏跟该 tab。
4. **连接树只含隔离的本地测试连接。** 内置「本地 SSH 夹具」与「夹具 SQLite」。允许命名并持久化到 `~/.omnipd-native/connections.json`（或 `$OMNIPANEL_NATIVE_HOME`）。用户新增 SSH 只允许 `127.0.0.1` / `localhost`；不写密码到该文件，不读正式 `~/.omnipd` 或官方 keyring。不点没有行为的假按钮，不接生产主机或生产库。
5. **AI 协议对齐官方名称与确认语义，不编造模式名。** 见 `docs/TERMINAL-AI-MODES.md`。Provider 适配器与隔离配置入口先落地；无密钥则保持未配置。本地 mock 必须标注「本地 mock 协议，不是真实模型」。生成的命令/SQL 只进入预览/待确认，不得自动执行。
6. **构建与验收。** 每轮产出带切片标识与新 mtime 的 binary；自动测试与 `--self-test` 必须跑过。桌面验收由父任务做，不能用上一轮 23:23 binary 的 GUI 结果套到新版本。

## 不做

- 不引入 WebView / xterm 伪装，不搬 GPL Zed 终端。
- 不 CloudAgent、不写回 Windows、不提交推送发版、不改官方检出。
- 不把「完全可用」当已验收口号；它是验收矩阵里的目标。
