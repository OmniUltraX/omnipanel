# 终端文档与 VT 视口重构（2026-11-12）

## 本次真实 GUI 结果补记（2026-11-12，Asia/Shanghai）

已核实 `chinese-direct-proposal-cancelled.webp`、`chinese-direct-ai-thinking.webp`、`sleep-ctrl-c-live-shell.webp`。白底与连续真实 history 是实质改善；但底部命令栏/status 仍在可见窗口之外，原先源码层面的 bounded 结论不成立。本轮视觉只能部分通过，不是终端可日用。

GUI 日志完整 11 字 chars=11/exact_standalone=true，首提案 `echo MOCK-ROUND8-FIRST` 可达。只取消、未批准第一条，因此没有第二条 GUI 提案证据；既不能说多步 GUI 失败，也不能说已通过。普通 prompt 中文 Enter 触发 AI 是直通模式的预期，不应被列为失败，更不能据此关闭 AI。

已通过的 GUI 项：两 tab、KEEP-VISIBLE、命令栏确认/取消、多行 paste 无自动提交、sleep Ctrl+C 后 echo、top 中文不 AI 和 Ctrl+C 后 echo。`q` 没有退出，仍未解决/验收。实拍还揭示冻结了 Readline paste 的 inverse 高亮，以及一次点击留下的单格 selection 与字符式假光标同时显示。后续最窄修复见 `ROUND15.md`，新 binary 必须重新实拍，不能套用旧结论。


范围：仅本地 `/workspace/omnipanel-native-mvp`，无提交/发布/Windows 写回，无真实 SSH 或外部模型，无正式数据根或 keyring 访问。数据库没有扩展。用户提供的实机图和认可设计是权威，不以自检替代视觉验收。

## 第十三轮判定

第十三轮视觉失败。参见已更新的 `ROUND13.md`。黑色大片不是截图缓存：`vt.rs` 的默认 FG/BG 仍为暗色，`TerminalView` 逐个单元格画背景，因此外壳改白无效。布局也不是换一个 min-height 能修好：完整 37 行 VT `size_full` / flex_1 与上层 `min_h(240)` 被塞入纵向滚动容器；其自然高度和追加卡片合计冲出 workspace，底栏被挤走。AI 数组一次性放在整屏 VT 后，未按输出分段，第二次工具提案还覆盖同一时间线 turn。

## 新结构

- `vt.rs`：默认单元格真正白底/深字；16 色调为浅色可读色，256 色和 truecolor 仍按 ANSI。快照分为固定几何的 active viewport 与独立于 display_offset 的 primary+retained-history document。
- 保留 2000 行 VT 环形历史，并在每次有限 parser batch 临时保留将被淘汰的行、精确计数后收回，提供单调 `line_base`；不猜提示符或靠绘制假文本补输出。文档锚点饱和后仍能拿到新命令输出。
- `TerminalDocument` 每个 `TerminalSession` 独立持有：`Pty(real cells)`、`Ai(turn index)`、`Followup(turn index)`，在 AI/真实结果边界冻结已完成的行，保留实际可编辑光标行；不清屏、不重建假 prompt。每条工具提案独立节点，每步仍单独批准。
- `TerminalView` 只渲染可变尾段，按实际使用行高布局；归档单元格与尾段共用 VT renderer。外层唯一 bounded viewport 测量 PTY 行列，绝不从 1 行尾段回测终端大小，因此不会产生“缩成 6 行/卡越长 PTY 越大”的反馈。
- alternate-screen / busy 显示原尺寸 VT，完全绕开 document scroller；退出后恢复文档。滚轮在文档模式交给 document，TUI 模式才发 VT scroll。
- scroll handle 与 element ID 都按 TabId 独立。跟随底部，但用户向上阅读时保留位置。没有输出的 pump 不再每 16ms 重绘整个历史；每次输入只物化未归档尾段。
- workspace/viewport min_h_0 + overflow_hidden；标签、工具条、命令栏和 status 明确不可压缩。会话树单行截断；tab 限宽。终端去掉重复的顶部标题行。内联卡宽度收紧，结果只显示摘要/退出码，协议和捕获细节默认折叠；本地 mock 身份保留在工具条，不冒充真实模型。

## 输入链路证据

公开句子无换行：`scripts/gui-round14-prompt.txt`，11 个汉字。live regression 真的把该文本 bracketed-paste 到本地 readline，经 GUI 同一 trusted-Enter classifier 得到同一 query，再传给 IR/HTTP fixture 编排。首条 `echo MOCK-ROUND8-FIRST`，消费真实 PTY 结果后第二条 `echo MOCK-ROUND8-SECOND`；IR 取消第二条只写一次，HTTP 逐次批准写两次。没有放宽 classifier 去接受缺字提示，也没有断言第十三轮究竟在哪一段丢字。

GUI 日志只记录公开夹具句：`[fixture-paste]` 长度/相等性，`[fixture-input]` 长度/相等性；仅完全等于公开句才打印原文，任何其他输入不记录内容。若 GUI 再提案 echo 整句，请先核对这两项而不是猜 clipboard 或路由坏了。

## 自动验证

构建条件：stable rustc 1.99.1，`CARGO_TARGET_DIR=target-rs199 CARGO_INCREMENTAL=0 RUSTFLAGS='-C debuginfo=0'`，cargo -j1。

- `round14-final-tests.log`：services 82、native 21（共 103）串行通过。新增真 VT 默认色、历史快照/alt-screen、内容高度、时间顺序、Tab 独立、环形历史饱和测试。
- `round14-regression.log` 的一次并发运行中，既有 HTTP PTY follow-up 测试得到空事件而失败；独立重跑 `round14-http-isolation-test.log` 通过，串行全套也通过。未确认偶发根因，不把这写成“所有运行都绿”。
- 最终 binary 与隔离 self-test 信息随后追加；旧的 `dist/omnipanel-native-round14-124229` 不包含最终 history-coordinate 改动，勿验错文件。

## 最小 GUI 验收（父进程实际操作，此 executor 没有 GUI 工具）

1. 新 HOME + 本地 mock + scale 1.5 启动最终 binary。1280×800 先连接夹具，白底深字的真实 prompt 应只有实际一行，不能有 37 行空 VT 将底栏挤走。看工具条日志 `[terminal-viewport]` 的测量，不用全局系统缩放补救。
2. 从 prompt 文件精确复制 11 字，粘贴后不自动提交；按 Enter。日志须 chars=11/exact_standalone=true，首提案须 FIRST。分别截“待批准”和“第一条完成/第二条待批准”：真实 PTY 输出应在两次卡片之间。取消 SECOND，不得写；再重试逐次批准两条。
3. 新建并连接第二 tab，确认历史/待批准/滚动位置互不串。长会话名必须单行。命令栏模式按 Enter 应提案并确认/取消；命令栏、status 始终完整。
4. 多行 paste 不提交；top 粘贴中文+Enter 不 AI，分别测 q 和 Ctrl+C；sleep 后 Ctrl+C+echo 应恢复。top/busy 时 VT 应占满 bounded viewport，不卡片参与滚动。

## 明确未验收与边界

- 新 binary 尚无桌面实拍，不能说视觉通过或已可日用。1280×800/scale1.5、顶部/底栏实际可见、真实滚动手感、TUI q 路径均由父进程本次验；旧 Ctrl+C GUI 结论不能覆盖此文件。
- 真实云模型、IME 未验收；粘贴不等于 IME。mock 标签必须留着。
- 归档单元格目前不随窗口宽度重新排版（超宽内容裁剪）；归档区尚未支持跨块拖选复制，可变 PTY 尾段已有选区/复制保留。这不是完整终端产品的最终实现。
- retained VT 历史依旧有界；单次命令超出 2000 行时只可保留剩余历史，不冒称无限输出。resize 中运行 TUI 的恢复/重排仍需专门桌面验证。

## 最终实验产物（非发布）

- `/workspace/omnipanel-native-mvp/dist/omnipanel-native-round14-124635`
- SHA256 `99ef6e0a0ba9b900842093b418091321b94fbb9bcb5df1cf6cb9974e6c394621`
- mtime **2026-11-12T12:46:35.340372+08:00（Asia/Shanghai）**；197350120 字节，inode 556504，nlink 1（独立副本）。
- 最后 source/build 核对：`round14-native-final.log` 21 项通过，`round14-release-check.log` 编译成功；确切 binary 的隔离 `round14-final-self-test.log` EXIT 0，含上述 11 字完整 live 路由和两步独立审批证据。此结论仅自动测试，不是 GUI 视觉通过。

启动：

```bash
OMNIPANEL_NATIVE_BIN=/workspace/omnipanel-native-mvp/dist/omnipanel-native-round14-124635 \
OMNIPANEL_NATIVE_HOME=/tmp/omnipanel-native-gui-round14-final \
OMNIPANEL_NATIVE_AI_MOCK=1 \
GPUI_X11_SCALE_FACTOR=1.5 \
/workspace/omnipanel-native-mvp/scripts/run-omnipanel-native.sh
```
