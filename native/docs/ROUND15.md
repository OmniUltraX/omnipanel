# 客户区固定底栏与输入显示修复（2026-11-12）

范围仍仅本地 checkout；无正式数据/真实 SSH/外部 AI/IME/Windows/发布。沿用用户实机浅色终端，不扩数据库。

## 真实 GUI 验收归档（2026-11-12，Asia/Shanghai）

父进程已实际操作并读过实拍。结论仅属于下述未改动的 `round15-130519`，不是完整终端验收。本次归档不新增实现、构建、GUI工作、打包或发布。

- 1280×800桌面、scale1.5、Windowed client **1264×728**；`launch.log` 记录 status bounds `(56,700) / 1208×28`，`status_in_client=true`。实拍中命令栏输入框、发送按钮、status完整可见，无裁切。
- 精确11字「请连续执行两条夹具命令」在直通模式按Enter得到 `echo MOCK-ROUND8-FIRST`。批准后真实history包含FIRST，随后 `echo MOCK-ROUND8-SECOND` **独立待确认**。取消第二条显示未写PTY，未出现SECOND执行。这次已有第二提案GUI证据，不再沿用第十四轮“仅取消第一条”的证据范围。
- 未观察到旧的中文黑选区、双光标或已取消卡仍许诺“将在当前会话执行”的措辞。
- 滚轮操作时底栏可见；**内容没有超过viewport，真正长历史滚动时底栏固定仍未验证，不能标通过。** 文件名中的 `after-scroll` 不扩大这一证据。

证据（现存文件）：

- 布局：`/workspace/verify-shots/round15/window-fit-footer-after-scroll.webp`
- 命令栏/底栏：`/workspace/verify-shots/round15/external-commandbar-footer-after-scroll.webp`
- 第一提案：`/workspace/verify-shots/round15/first-proposal-awaiting-approval.webp`
- 第一条真实输出：`/workspace/verify-shots/round15/first-approved-pty-output.webp`
- 代表图（父已读）：`/workspace/verify-shots/round15/first-result-second-proposal-pending.webp`
- 第二条取消：`/workspace/verify-shots/round15/second-cancelled-no-pty-write.webp`
- 几何/完整11字日志：`/workspace/verify-shots/round15/launch.log`

未解决/未验照旧：top的q未退出；真实模型与IME未测；跨block复制、窄窗历史reflow限制；并发HTTP捕获空事件偶发未解决。不得据此称全部可用。

## 根因证据与本次改动

1. **底栏不是缺一个 flex-shrink。** Round14 GUI 的 `[terminal-viewport]` 为 height=708；加上 tabs32、toolbar32、status28 恰是请求的 800 logical client。截图却在桌面任务栏处截断，status 不在可见区域。启动仍把1280×800当作逻辑客户区请求，而不是结合 scale1.5 的 display visible bounds；WM titlebar/dock 也在客户端之外。`WINDOW_MIN_H=600` 同样可能阻止 scaled 小屏缩小。
2. 启动改为从 GPUI display.visible_bounds 计算初始客户区上限，给服务器装饰/任务栏留余量（X11该API目前默认全屏bounds），最小尺寸不再超过初始可容纳尺寸。不改字体或系统缩放。
3. NativeApp root 显式使用 **window.viewport_size()**。status 用 root absolute bottom；主体用 top0/bottom(status height) 的独立区域。命令栏同样钉在 pane bottom，VT/document viewport 用 top0/bottom(commandbar height)。这两条 chrome 均不参与滚动内容的自然高度计算，不在 scroll 的尾部。
4. 新日志 `[window-fit]` 记录 display可见区/初始client；`[shell-layout]` 记录实际 client、status paint bounds、status_in_client 以及 window bounds。源码和几何自动测试不能代替截图；本次父进程已核对实拍底部，具体范围以上节归档为准。
5. 双黑块有独立确定性来源：旧 renderer 用“▌”替换实际单元格字符；一次 focus click 又永久设置单格 selection，反转空格为黑块。本次不改任何实际字形，在真实光标坐标只画一个 focused beam；点击只聚焦，拖动才建立浅蓝选择，输入/内容更新清掉过期选区。
6. 历史中文黑底不是给整屏强行去 ANSI：归档 renderer 接收 selection=None，冻结的黑色来自真实 VT 的 Readline active paste region inverse SGR。原实现 Enter 后发送 Ctrl+U，**未等回显就冻结这一行**。现在直通 AI 边界先只冻结已完成行，等待真实 cleared prompt 回显后再把真实 prompt cells 插到 AI 节点前；用户请求作为正常语义事件显示。保留真正命令输出的 ANSI/inverse。新增 live fixture style 日志验证 paste/clear 两个时刻的实际 cell 背景。
7. 卡片取消后右侧为“已取消”；批准后先为“执行中”，收到真实 OSC133 D 后才显示“已执行 · 退出码 n”。历史卡没有批准按钮，不再同时许诺“将在当前会话执行”。

## 自动验证

stable rustc1.99.1 / target-rs199 / -j1 / CARGO_INCREMENTAL=0 / RUSTFLAGS='-C debuginfo=0'。
`round15-tests.log` services82 + native23 串行通过；新增 scaled display 初始窗口适配、Readline inverse 不能冻结到历史、取消/真实退出状态断言。另有 `round15-live-paste-style.log` 和最终 binary 隔离 self-test，产物信息随后追加。
既有并发 HTTP 捕获空事件偶发未解决，本轮没有无界扩展排查。不能将串行通过描述为所有并发运行全绿。

## 本次 GUI 原验收范围（已执行，结果以上节为准）

A. 在1280×800桌面、scale1.5启动最终独立binary与新HOME。连接本地夹具，切命令栏模式：**发送按钮、整个输入框、底部status必须同一张实拍完整可见**；滚动终端/切直通时status固定不动。核 `[window-fit]` / `[shell-layout] status_in_client=true`，但日志不能替代截图。不要改系统缩放或缩小字体。顺便看当前prompt应只有一个beam，已取消卡不能写“将在执行”。

B. 回直通，从 `scripts/gui-round14-prompt.txt` 精确粘贴11字后Enter（这是预期触发AI）。首提案 FIRST，**批准第一条**；截真实 `MOCK-ROUND8-FIRST` PTY输出与 SECOND独立待确认卡同屏，随后取消第二条。确认没有 SECOND执行输出；同一flow内结果在两次卡之间。不要拿“取消第一条”当第二步验收。

不泛化重测既有两tab/普通中文Enter/多行paste/sleep/topCtrlC。q仍未退，真实模型/IME仍未验收。本次底栏完整可见与直通FIRST→真实结果→SECOND单独确认/取消已有实拍证据；长历史滚动固定仍未验证，不扩展为全量GUI通过。

## 最终实验产物

- `/workspace/omnipanel-native-mvp/dist/omnipanel-native-round15-130519`
- SHA256 `03980998499a1709c81b733baea4caca893cd289d6b451da368148a8d6a8d067`
- mtime **2026-11-12T13:05:19.142252+08:00（Asia/Shanghai）**；197389488字节，inode 556505，nlink 1。
- `round15-final-build.log` 成功；本文件的独立 HOME `round15-self-test.log` EXIT0，含完整11字、FIRST/SECOND真实PTY审批链。
- Live VT style 已证明：paste 后 inverse_cells=11、Ctrl+U真实回显后 inverse_cells=0（普通和末尾换行两种）；不是猜测或全局去色。

```bash
OMNIPANEL_NATIVE_BIN=/workspace/omnipanel-native-mvp/dist/omnipanel-native-round15-130519 \
OMNIPANEL_NATIVE_HOME=/tmp/omnipanel-native-gui-round15-final \
OMNIPANEL_NATIVE_AI_MOCK=1 GPUI_X11_SCALE_FACTOR=1.5 \
/workspace/omnipanel-native-mvp/scripts/run-omnipanel-native.sh
```

## 后续设计收敛实现（不回写本轮证据）

用户指出部分实现不等于设计完成后，已继续本地终端视觉/交互收敛，见 `docs/TERMINAL-DESIGN-CONVERGENCE.md`。该文记录新的独立binary及待实拍项；本文件上述round15的真实证据、binary/hash/mtime保持不变。误发DiskTree功能未纳入。不能把本轮仅空内容滚轮的结果当新binary长历史固定底栏已过。

后续140519实拍仍未通过设计（黑主按钮/tiny pill/淡绿边），但真实120行长历史滚动与固定底栏取得证据。新的blue-input定向修复根因和待GUI状态记录于设计收敛文档顶部；不改变本ROUND15历史事实。
