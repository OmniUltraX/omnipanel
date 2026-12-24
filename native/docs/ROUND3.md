# 第三轮：终端颜色/滚动/选区，以及提取官方 SqliteDriver

本轮在第二轮桌面验收通过（`verify-shots/round2/`）之后进行。仍只改独立副本，不接生产，不安装 IME，不驱动 GUI。视觉与协议基线仍是官方检出 **0.8.58**；不声称已全对齐 0.8.59（commit `91ea8c63…` 未读取）。

## 1. 终端

- **ANSI 颜色**：VT 快照每个单元格带前景/背景。支持常用 16 色（`CSI 3x/4x/9x/10x`）、xterm 256 色索引，以及真彩色 `CSI 38;2;r;g;b` / `48;2;r;g;b`。反色属性会交换 fg/bg。原生视图按连续同色 run 绘制。
- **滚动历史 / 返回底部**：VT 网格现在保留 2000 行滚动历史（`total_lines = screen + history`）。鼠标滚轮滚动历史；工具栏在离开底部时显示「返回底部」。新输出时若已在底部则跟随，若已上滚则保持偏移。
- **选区与复制**：鼠标拖选单元格（宽字符按双列命中）。复制走 GPUI 正式 API `ClipboardItem::new_string` + `write_to_clipboard`，**不读取**剪贴板。快捷键是 **Ctrl+Shift+C**，避免占用 **Ctrl+C**（仍发给 PTY）。工具栏有「复制选区」。
- **中文宽字符 / IME（诚实说明）**：VT 层识别 `WIDE_CHAR` 并跳过 spacer，渲染按双列宽近似。这不是 IME 合成或上屏验证。未安装输入法，**不标 IME 通过**。状态栏与工具栏仍写「IME 未测」。
- 原行为：`q` / Ctrl+C / 大小写 / resize 的自动测试均保留。

自动测试在 `omnipanel-app-services` 的 `vt::tests`：16 色与真彩色、滚动后回到底部、选区文本、宽字符占列。`--self-test` 含 `color-ok`、`scroll-ok`、`selection-ok`。

## 2. 官方 SQLite 驱动提取（门面真正调用）

没有再停在「官方模块私有、不能接」。按授权把官方 0.8.58 `omnipanel-db` 中 SQLite 路径所需源文件复制到本副本 crate `omnipanel-db-sqlite`，并在本副本内公开 `SqliteDriver` / `DbDriver`。

- 来源、许可、文件清单与适配层见 `crates/omnipanel-db-sqlite/ORIGIN.md` 和 `LICENSE`。
- **未改官方检出**，未开 `host`，未带入其它引擎或 `omnipanel-store`。不是声称上游已经公开该驱动。
- 错误类型：官方构造器与本 workspace `omnipanel-error` 同名；提取 crate 依赖本地 error，避免再编一份 0.8.58 error。门面把 `OmniError` 转成 `anyhow::Error`。官方 `sqlite.rs` 函数体未改。
- 夹具仍只在隔离目录播种。`list_tables` / `preview` / `count` / 只读查询走 `SqliteDriver`。写语句与多语句在调用 driver **之前**拒绝。官方 `wrap_select_with_limit` 用于包装；若官方因已有 LIMIT 而跳过，门面仍再套一层页大小上限。取消标记保留。
- 不读取用户或生产 `~/.omnipd` 数据库。

## 已知差异

- 基线是 0.8.58 提取，不是 0.8.59。
- 官方 `QueryResult` 单元格是 `serde_json::Value`；门面为既有表格 UI 转成字符串（BLOB 显示为 `<blob N bytes>`），并附加分页 `total`。
- 未接生产连接，未扩全产品模块。
- 终端选区是单元格级，不是字素簇级 IME 编辑。滚动方向以桌面复验为准（滚轮上滑进入历史）。
- 256 色立方按 xterm 标准公式映射；默认 16 色是接近官方暗色壳的固定调色板，不是从 Tauri xterm 主题文件逐值抄过来的。
- IME 未测。

## 建议桌面验收

1. 冷启动仍只有「本地终端」标签（第二轮行为应保持）。
2. 连接后 `echo MVP-SSH-OK`、`echo MVP-CASE-OK`；`top` 后 `q` / Ctrl+C 回到 `mvp$`（末帧留在主缓冲仍属预期）；拉伸后 `stty size` 随行列变化。
3. 颜色：在终端执行 `printf '\033[31;44mRED\033[0m \033[38;2;10;20;30m\033[48;2;200;150;100mTC\033[0m\n'`，应看到红字蓝底和真彩色块。
4. 滚动：输出超过一屏后用滚轮上翻应看到历史，点「返回底部」回到提示符附近。
5. 选区：拖选文本，Ctrl+Shift+C 或「复制选区」复制；Ctrl+C 仍应能中断 `sleep`。不要用读取系统剪贴板的方式来“验证别人的内容”。
6. 数据库：items/meta 翻页；只读 SELECT；UPDATE 拒绝。侧栏 meta 后查 items，状态栏仍应写 items。
7. IME 仍不标通过。

## 本轮自动测试（2026-11-11，中国标准时间 / Asia/Shanghai）

- 提取 crate：`cargo +stable test -p omnipanel-db-sqlite -j1`，15 通过 / 0 失败，约 23:18:50。
- 门面：`cargo +stable test -p omnipanel-app-services -j1`，19 通过 / 0 失败，23:19:01。
- 原生：`cargo +stable test -p omnipanel-native -j1`，10 通过 / 0 失败，23:20:35。
- 构建：`cargo +stable build -p omnipanel-native -j1`，rustc 1.99.1，`target-rs199`，23:23:07，二进制约 174M。
- `--self-test`：23:23:15 通过（含 `driver-sqlite-ok`、`color-ok`、`scroll-ok`、`selection-ok`）。隔离目录 `/tmp/omnipanel-native-self-test-round3`，未改生产 `~/.omnipd`。
- 本环境未打开 GUI（实现轮）。桌面验收由父任务完成，见下一节。

## 桌面验收（2026-11-11，中国标准时间 / Asia/Shanghai）

父任务在 **23:23:05 +0800** binary（约 174M，`target-rs199/debug/omnipanel-native`）上完成 GUI 行为验收，**通过**。截图在 `verify-shots/round3/`。这是 GUI 行为验证，不单凭界面判断 SqliteDriver 来源（驱动来源仍以自动测试 / `ORIGIN.md` / `--self-test` 的 `driver-sqlite-ok` 为准）。

实测（与截图文件名对应）：

1. 冷启动仍只有「本地终端」标签（`01-cold-start-terminal-only-tab.png`，23:25）。
2. ANSI 16 色与真彩色可见（`02-ansi-red-blue-and-truecolor.png`，23:26）；256 色盘 196 红可见（`14-256-color-palette-196-red.png`，23:36）。
3. `seq 150` 后滚轮上翻 18 行成功（`03-history-scrolled-18-lines.png`，23:27）；「返回底部」回到提示符附近（`04-history-returned-bottom-prompt.png`，23:27）。
4. 选中 `NATIVE-COPY-ROUND3`，复制后粘贴到应用自己的查询框，文本完全一致（`05`–`07`，23:28–23:31）。
5. Ctrl+C 中断 `sleep`（`08-sleep-30-interrupted-by-ctrl-c.png`，23:31）；`top` 后 `q` 退出，主缓冲保留末帧（`09-top-q-exit-prompt-retained-frame.png`，23:32）。
6. items 翻页 51–100（`10-items-pagination-page-51-100.png`，23:32）；侧栏点 meta 后再查 items，状态栏仍为 items（`11-meta-selected-items-query-status-items.png`，23:33）；UPDATE 被只读守卫拒绝（`12-update-rejected-read-only-guard.png`，23:34）；meta 单页 20 行（`13-meta-table-single-page-20-rows.png`，23:35）。

**仍未测：** IME / 中文输入法合成上屏。不得把第三轮写成 IME 通过，也不得把「完全可用」或「已全对齐 0.8.59」写进结论。

后续轮次若编出新 mtime 的 binary，必须重新做 GUI 回归，不能把本节 23:23 结果套到新版本。
