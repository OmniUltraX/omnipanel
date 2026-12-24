# 第十三轮：浅色会话树与终端内联 AI（2026-11-12）

## 桌面结论：视觉失败，不得用本轮自检声称界面完成

实拍 `05-inline-pending.webp` / `08-first-approved-result.webp` / `14-two-sessions-tabs.webp` 已证明：深色 VT 默认单元格仍覆盖浅色壳，完整网格 + `size_full/flex_1/min_h(240)` 的内在高度挤掉确认区/底栏，所有 AI 追加在同一个 VT 后，不是真正连续文档。下文「白底」「插在终端流里」是当时实现意图，不是已验收事实。第十四轮从 VT 调色板、文档分块和独立视口结构修正，待新 binary 实机复验。


切片：`round13-inline-light-term`。基线仍是官方 0.8.58，不是 0.8.59 全量对齐。只改独立副本 `/workspace/omnipanel-native-mvp`。对照图（权威）：

- 用户原图 `/workspace/omnipanel-native-design-refs/user-terminal-actual.png`（83275 字节）
- 已认可设计 `/workspace/omnipanel-native-design-refs/approved-terminal-design.jpg`（179105 字节）

授权 t35u：「这种风格做的了吗？搞一下吧」。本轮落地可运行新 binary，不是再出设计研究。不扩数据库，不调用默认 root 下的官方 server，不连真实 SSH/云，不写生产 `~/.omnipd`，不发布。

## 做了什么

- 工作台改用官方 `tokens.css` 浅色 token（白底终端、浅会话树），与用户实拍和认可设计一致。未假装官方只有浅色（官方也有暗色）。
- 左侧「会话」树列出**真实**本地终端 tab（绿点、now），不虚构用户机上的 3mact/Windows 主机。
- 顶栏 tab 为「本地终端 · {意图}」，工具条收成 LOCAL / Linux / 直通·命令栏 / 模型待配置或本地 mock 标签 / `bash · Linux · 列×行`，保留连接、粘贴、复制。
- AI「思考完成 / 展开」、绿色「待确认」（同意并执行 / 取消）、蓝色跟进文本，插在终端流里（滚动布局，PTY 最小高度保留），**不是右侧 chat，也不是挡住 PTY 的固定底卡**。
- 同意后仍把真实命令写入当前夹具 PTY；取消不写；时间线不预填或伪造 `cargo test` 之类输出。busy/TUI 仍占满舞台（与第十二轮控制键约定一起保留）。
- 双模式、粘贴、逐次确认、tab 隔离、Ctrl+C / `q` 送达，上一轮逻辑未撤。

## 自动测试与产物

- 门面 `exercise_inline_ai_timeline` 与单元测试通过；原生 18 个测试通过。
- 独立副本 `dist/omnipanel-native-round13-122315`（inode 556501，nlink 1），197355792 字节，mtime **2026-11-12 12:23:15.933949114 +0800**，SHA256 `69f9d77eee3d0968fbed6c1fdd82ae8b9c5a3b0373e32ce83a430dc72961418c`。
- 隔离 `OMNIPANEL_NATIVE_HOME=/tmp/omnipanel-native-self-test-round13` 的 `--self-test` 于 **12:23:44 +0800** EXIT 0，含既有 paste / top 键标志和 **`terminal-inline-ai-ok`**。
- 官方 `~/.omnipd` 目录 mtime 仍为 11:19:35.025（此前误触官方 server `--version` 留下的记录，本轮自检未再改）；`store` 仍为 09:09:26.866。`dist/gui-scale` 仍为 1.5。

**自检通过不等于桌面通过。本 binary 的 GUI 尚未复验，不能标完全可用，也不能把第十一/十二轮结论套到此文件。**

## 桌面复验步骤（父进程截图，本环境不打开 GUI）

```bash
OMNIPANEL_NATIVE_BIN=/workspace/omnipanel-native-mvp/dist/omnipanel-native-round13-122315 \
OMNIPANEL_NATIVE_HOME=/tmp/omnipanel-native-gui-round13 \
OMNIPANEL_NATIVE_AI_MOCK=1 \
  /workspace/omnipanel-native-mvp/scripts/run-omnipanel-native.sh
```

先核：mtime **2026-11-12 12:23:15.933 +0800**，`--help` 为 `round13-inline-light-term`，`window.scale_factor=1.5`。不要用 111501 / 105742。`OMNIPANEL_NATIVE_AI_MOCK=1` 只是标明的本地协议 mock，不是真模型。

建议：

1. 浅色壳：会话树、浅色 tab、紧凑工具条、白底终端，无右侧聊天栏。
2. 连接本地夹具，直通。粘贴「请连续执行两条夹具命令」后 Enter：应出现内联「思考完成」和「待确认」，PTY 提示符/历史不被固定卡挡住。
3. 「同意并执行」后，夹具命令的**真实** PTY 输出出现在终端里（不要期望设计稿里的 cargo test 假输出）。「取消」不写 PTY。
4. 多步时上一轮卡片留在流里，新的待确认出现在后面。
5. 回归：`top` 期间画面仍是满台 TUI，Ctrl+C / `q` 可退；sleep 粘贴 Enter 不进 AI；空闲中文 Enter 仍进 AI。命令栏底栏仍在。

失败：仍是暗色测试面板、右侧 chat、底卡挡住 PTY、同意后没有真实输出或出现伪造输出、TUI/粘贴/隔离回归失败。通过只能写在对本 binary 的实拍上。
