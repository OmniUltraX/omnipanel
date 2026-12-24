# 第二轮：状态栏/标签、官方 db 评估、top 留屏调查

本轮在第一轮桌面验收通过之后进行。第一轮截图在 `verify-shots/round1/`。仍只改独立副本，不接生产，不安装 IME，不驱动 GUI。

**第二轮桌面验收已通过**（截图 `verify-shots/round2/`，2026-11-11 23:07–23:10 中国标准时间）：冷启动仅「本地终端」标签；侧栏 meta 后查询 items，状态栏为「数据库 · 只读查询 · items · …」；模块切换后查询上下文保留；echo / 翻页 / UPDATE 拒绝均通过。IME 仍未测。第三轮见 `docs/ROUND3.md`。

## 1. 状态栏跟活标签（已修）

实测问题：在侧栏选中 `meta` 后运行 `SELECT … FROM items`，标签和表格已是「查询结果」，状态栏仍写「数据库 · 只读查询 · meta · 1–50 / 100」。

原因：状态栏使用了侧栏的 `current_table`，而不是当前活标签上的查询上下文。

修复：

- 运行查询时把 SQL 存到查询标签上下文，并用 `query_source_label` 从 `FROM` 解析简单表名（解析不到则用「查询结果」）。
- 状态栏文案由纯函数 `status_left(LiveWorkspace)` 生成：表浏览用表名，只读查询用查询标签，终端不出现表名。
- 启动时只打开「本地终端」标签；进入数据库模块才打开 `items`（或其他夹具表），终端视图不再挂着 items 标签。
- 标签栏按模块过滤；只在当前模块可见标签多于一个时显示关闭按钮。

自动测试在 `omnipanel-native` 的 `workspace_status`：查询 `FROM items` 时即便侧栏会是 meta，状态也必须是 `数据库 · 只读查询 · items · 1–50 / 100`。

## 2. 官方 omnipanel-db 接入（尽力评估，未硬接入）

在只读官方检出 `/workspace/omnipanel-docker-check/fixed` 上解析了 `default-features = false, features = ["sqlite"]` 的 `cargo tree`：依赖图保持窄路径（无 sqlx / mysql / postgres / mongodb / tiberius / omnipanel-store）。

但无法在不改官方检出、不开启全引擎的前提下构造官方驱动：

- `SqliteDriver` 在私有 `mod sqlite` 中，`lib.rs` 没有 `pub use`。
- 公开的 `connect()` / `connect_exclusive()` 都在 `feature = "host"` 后面，而 `host` 还会打开 mysql、postgres、sqlserver、qdrant、redis、mongodb 以及 `omnipanel-store`。

因此没有把官方 crate 留在本 workspace 依赖里（避免无收益地编入第二份 `omnipanel-error 0.8.58`，也避免误开 `host`）。夹具查询继续走已对齐的门面：`list_tables` / `preview` / `execute_readonly` / `__omnipanel_wrap__`。结论记在 `OFFICIAL_DB_REUSE_STATUS` 及其单元测试中。

下一轮若要真正调用官方驱动，需要官方把 `SqliteDriver` 在 sqlite feature 下公开，或单独抽取一份不改发布检出的 driver 源文件到本副本（仍不要开 `host`）。

## 3. top 退出留屏（已调查，不强制清屏）

第一轮桌面复现：`q` / Ctrl+C 后 `mvp$` 回来，但末帧还在。状态栏无「备用屏」。

本机实测（与夹具相同 `TERM=xterm-256color`，`LANG=C.UTF-8`）：

- `/usr/bin/top` 来自 `procps` 2:4.0.4-9。
- terminfo 存在，且 `smcup=\E[?1049h\E[22;0;0t`，`rmcup=\E[?1049l\E[23;0;0t`。
- 实际 PTY 捕获中 **没有** CSI `?1049h` / `?1049l` / `?1047` / `?47`。top 用 `CSI H` / `CSI 2J` 画在主缓冲上；退出时为 `ESC[?1l ESC> ESC[25;1H CR LF ESC[?12l ESC[?25h ESC[K` 然后 shell 打印 `mvp$`。从最后一行发出的 CR LF 会让主缓冲上滚一行，首行表头可能离开，但末帧主体仍在。

结论：这是该版本 top **不进入备用屏、把末帧留在主缓冲** 的正常行为，不是我们 CSI ?1049 恢复缺陷。第一轮的 `1049h/l` 单元测试仍然成立，只是这条 top 路径走不到它。按要求不为主视图强制清屏。相关回归测试：`procps_top_exit_leaves_primary_frame_without_alt_screen`。

## 未覆盖

- IME 仍未测，不安装输入法，不改主机布局。
- 未做终端真彩色 / 滚动 / 选区（本轮优先 1–2 项，不挪延）。
- 未接生产连接，未扩全产品模块。
- 官方 `SqliteDriver` 仍未在运行时调用。

## 建议桌面复验

1. 冷启动：终端视图的标签栏只有「本地终端」，没有预先挂上 items。
2. 切到数据库：这时才出现 items（或当前表）标签；分页仍正常。
3. 先点侧栏 `meta`，再运行 `SELECT id, name, value, group_name FROM items WHERE id <= 100`：标签为「查询结果」，表格为 items 查询行，状态栏应为「数据库 · 只读查询 · items · …」，不得再写 meta。
4. 回到终端再进数据库，标签不应串到终端模块。
5. `top` 后 `q`：提示符回来、末帧仍在，属预期，不要当回归失败。
6. 第一轮已通过项（echo / 大小写 / resize stty / 翻页 / UPDATE 拒绝）应仍可用。IME 仍不标通过。

## 本轮自动测试（2026-11-11，中国标准时间 / Asia/Shanghai）

- 门面：`cargo +stable test -p omnipanel-app-services -j1`，14 通过 / 0 失败，22:57:20。
- 原生：`cargo +stable test -p omnipanel-native -j1`，10 通过 / 0 失败，22:59:09。
- 构建：`cargo +stable build -p omnipanel-native -j1`，rustc 1.99.1，`target-rs199`，23:04:07，二进制 173M。
- `--self-test`：23:04:17 通过（`tables=items,meta`、`alt-screen-ok`、`resize-ok`、`readonly-select-ok`）。隔离目录 `/tmp/omnipanel-native-self-test-round2`，未改生产 `~/.omnipd`。
- 本环境未打开 GUI。
