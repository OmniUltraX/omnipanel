# 终端设计收敛：实现映射与待实拍项

2026-11-12，Asia/Shanghai。仅本地独立副本；没有 GUI 操作、正式环境、Windows 写回、发布或新 Page。误发 DiskTree 要求未纳入，未加入目录弹层/切目录/扫描。**目标是忠实设计，不以自动测试声称 100% 或视觉通过。**

## 2026-11-13：功能迁移单独验收

本轮默认真实local/PTy与通用SSH首批见 [NATIVE-REAL-SESSIONS.md](NATIVE-REAL-SESSIONS.md)，完整功能映射见 [TERMINAL-FEATURE-PARITY.md](TERMINAL-FEATURE-PARITY.md)。最终094311产物保留标题栏/selection/controls源码hash；core17/services88/native38与精确binary自检过，但新GUI未启动，不代表新binary已实拍。下列旧视觉记录不能替代真实会话与完整功能验收。

## 历史164113：菜单窄项真实GUI通过，持续边拖桌面仍未验

2026-11-12（Asia/Shanghai）。只改`app.rs`、`terminal_toolbar.rs`、`document_selection.rs`；其余161003 manifest源文件hash逐项不变，titlebar/minfix/compact结果/VT/彩色prompt/输入matcher/两步审批服务均未改。没有自行启动桌面、没有新Page/打包/发布/生产/Windows/云/IME/DiskTree操作。

### 164113真实GUI窄项已通过（2026-11-12 16:50 Asia/Shanghai归档）

本次**仅更新既有README/验收矩阵/本文**，停止新增实现、GUI与build；没有新Page/打包/发布，binary和所有artifact元数据均不改。

父已核实，本执行者只读核对三图及`/workspace/verify-shots/menu-edge-164113/launch.log`：
- `mode-keyboard-second-selected.webp`：pointer移走后Down/Down/Up/Down，浅蓝底深字键选正确移动；Enter切命令栏。PTY prompt不变，未submit、未触发AI。
- `cwd-commandbar-paste.webp`：更多菜单复制选区disabled，Down两次/Enter复制真实cwd；命令栏仅paste **`/home/box`**，与toolbar一致，9chars/9bytes，无submit；随后清空，日志输入计数回0。
- hover与键选同色、Escape及外点close均通过；`terminal-menu-outside-closed.webp`保留外点关闭与已清空输入。appfixture已关闭，日志`disconnect_requested=true`；此次无pending，故`cancel_ai=false close_unapproved_slot=false`是实际状态，不能改写成pending安全清理复测。
- canonical client1024×576、scale1.5、actualClient、status_in_client=true由本次log确认。**不把本次窄菜单验收扩为titlebar全部操作/min拖动/审批链/混选等重新验证**；此前证据仍按152017/161003等原binary归属。
- **桌面持续dragscroll未验**：工具不能保持pressed静止，未继续重试；共享生产timer的真实GPUI输入+clock证据保留，但不升级成桌面通过。

剩余分开记录：**实际设计校准/交互未验**为字体字重/行距/图标基线/留白尚未逐项pixel-perfect核准、桌面持续边拖未验；未迁移模块明确disabled，不伪装完整产品。**运行/兼容边界**为q粘贴Enter后退出未解、HTTP并发偶发、极大历史/复杂TUI/高级ANSI装饰未穷尽、真实IME/云模型/生产环境未验及locale未知。不用后一类掩盖设计差距，仍不称100%。

### 两项根因、实际修改与证据边界

1. **菜单键选不是失去focus，而是SDK默认accent近白灰。** 实际Theme读取为HSL L=0.961（约`#f5f5f5`）；SDK`MenuItemElement`将同一`tokens.accent`用于selected与hover，只有primary蓝并不影响它。生产Light主题初始化后用sanctioned `Theme::update`统一设accent `#dbeafe` / foreground `#174ea6`；没有给Button/Popup实例追加hover/focus/active闭包，不重现duplicate-hover panic。
   - 真GPUI TestPlatform Window::draw/layout/prepaint/paint检测**实际painted quad**，不是只assert token。指针移离popup后Down首行、Down第二行、Up首行，蓝色矩形确实移动；popup真实FocusHandle仍focused，Enter触发External；pointer hover得到同位置同颜色矩形。512/736/976 pane都过。
   - Escape与外点关闭、disabled不激活、CopyCwd写真实TestPlatform clipboard，内容精确`/tmp/public-fixture-with-long-name`。菜单输入测试宿主的Root fallback计数0；生产Root的`toolbar_menu_open`早退门闩保持不变。测试clipboard是测试平台内存，不改桌面clipboard。
2. **持续拖滚测试发现一个真实几何错误并修复，而不是把未验桌面当bug。** 原viewport取scroll内容内absolute canvas bounds；实绘第一tick后viewport从`y=0`变为`y=-14.5`（400×180未变），内容偏移被误当viewport偏移，边缘速度错误加大。失败实证在`terminal-menu-edge-before-viewport-fix.log`。生产和测试均改用同一个真实`ScrollHandle::bounds()`固定viewport；**不手调scroll offset补假数据，不新增滚动系统**。
   - 抽出唯一生产30ms `spawn_drag_timer`，NativeApp原captured TabId/busy/TUI/dragging门闩不变，测试也调用该scheduler与同一`edge_tick`。
   - 真mouse down + 一次pressed-left move到edge，不再move；test clock六次31ms，真实offset逐tick **-14.30, -28.60, -42.90, -57.20, -71.50, -85.80**，viewport始终固定。mouseup后task=None，随后300ms **零新增tick、offset不变**。
   - 再以真实mouse down/move启动两tick，保持left pressed，用测试宿主F6键事件切session；旧offset **-114.40**、新tab **0**，300ms后均不变、timer零新增tick。F6只是测试宿主切tab动作，**没有为产品新增快捷键**。此测试验证GPUI输入/真实滚动几何/共享scheduler和per-tab取消，不声称实例化完整SSH NativeApp，更不是桌面按住静止通过。

### 自动检查与独立产物

native **38 passed**（其中含真实GPUI draw/input，不是38项全GUI），services **85 passed**串行；生产feature build通过。rustc/cargo1.99.1，`CARGO_TARGET_DIR=target-rs199 CARGO_INCREMENTAL=0 RUSTFLAGS='-C debuginfo=0'`，`-j1`。**精确新binary隔离selftest EXIT0**；双模式公开11/33输入、FIRST真实exit0→SECOND独立提案/取消继续通过。q粘贴Enter后退出的已知false仍记录，HTTP并发偶发未解决，没有用EXIT0粉饰。

- `terminal-menu-edge-regression.log`：可见focus/hover quad移动、held-edge多tick/mouseup/tab取消数值。
- `terminal-menu-edge-services-tests.log`、`terminal-menu-edge-build.log`、`terminal-menu-edge-164113-self-test.log`。
- manifest `terminal-menu-edge-artifact-164113.json`（全部source hashes、3文件变更清单、旧binary未覆盖）。

binary `/workspace/omnipanel-native-mvp/dist/omnipanel-native-menu-edge-164113`；SHA256 `c0cf0a604d1f0f8d22bcfb4b98dbe48e5b1cf23b6f6cb525f1897392f24360f8`；mtime **2026-11-12 16:41:13.736858647 +0800 (Asia/Shanghai)**；198640136 bytes。161003及所有旧产物未覆盖。

```bash
OMNIPANEL_NATIVE_BIN=/workspace/omnipanel-native-mvp/dist/omnipanel-native-menu-edge-164113 \
OMNIPANEL_NATIVE_HOME=/tmp/omnipanel-native-menu-edge-gui-164113 \
OMNIPANEL_NATIVE_AI_MOCK=1 OMNIPANEL_NATIVE_FIXTURE_INPUT_TRACE=1 \
GPUI_X11_SCALE_FACTOR=1.5 OMNIPANEL_NATIVE_CLIENT=1024x576 \
/workspace/omnipanel-native-mvp/scripts/run-omnipanel-native.sh
```

默认fit：删去CLIENT并用新的`/tmp/omnipanel-native-menu-edge-default-164113` HOME。仅父开启真实桌面；没有从Shell开GUI。

### 本次已执行的最小GUI脚本归档（第1/2项通过，第3项桌面未验；不再自行重测）

1. **可见键选/Enter（无PTY写入）**：新home连接自己的本地夹具、无pending；点toolbar“直通/命令栏”模式菜单，**将指针移到菜单外空白处，不点击**。逐次Down→第一项“直通 · 终端输入”浅蓝/深蓝文字；再Down→第二项“命令栏 · 外部输入”；Up回首项；再Down、Enter→关闭，模式变“命令栏”，底部input获得焦点。终端不得收到方向转义串或换行。截图保留指针不在选中项时的蓝色键选。
2. **Escape/外点/hover及可预测cwd复制**：fresh home无选区时点“更多”(`…`)，移走指针后Down两次（Copy disabled被跳过：第1=粘贴，第2=复制当前路径）、Enter。通过toolbar粘贴或命令栏Ctrl+V只paste、不按Enter，文本应与toolbar实际OSC7 cwd相同（不假定路径一定`/tmp`）。再开菜单，hover一项应同样蓝色；Escape关闭；重开后在terminal空白外点关闭，不触发该菜单动作。不要选择清屏/断开来证明键选。
3. **只在工具能保持pressed时做桌面边拖**：有120行真实overflow，在viewport下缘按住静止2–3s，滚动应连续而非必须move才滚，title/input/footer保持固定；mouseup停，切tab无串滚。若工具仍立即mouseup，记**桌面未验**，引用上面的真实GPUI输入+clock数据即可，别反复重试或补造通过。新binary title/min/两步链/混选不继承161003全绿，需要日后针对变更确认，但本轮不用无界重跑。

### 仍未声称完成

菜单新颜色/焦点视觉已由164113真实GUI通过；桌面持续held-edge尚未验。已支持的终端字体、间距、图标基线仍未pixel-perfect逐项核准；极大历史/复杂TUI/高级ANSI装饰未穷尽，详情协议区按设计不进入主流混选。未迁移模块明确disabled，locale未知不假装监测；q和HTTP并发偶发另列。真实云模型/IME/生产兼容未验是另一类别，**不是实际设计差距的替代借口，不报100%**。

### 161003真实桌面证据归档（不转嫁给新binary）

父已核实 `/workspace/verify-shots/terminal-complete-161003/`：
- `canonical-connected.webp` / `default-fit-maximized.webp`：canonical/default实际Client fit，无第二系统框，彩色真实PS1、toolbar/footer同屏。minimum此次只有log；拖动min真正通过仍引用152017，不把此次log当重新probe。
- `pending-second.webp` / `first-executed-compact.webp` / `second-cancelled.webp`：两个tab、模式切换、粘贴不自动提交、approval阻止模型切换。**部分早期拷贝是10字错误输入，最终才11字/33bytes exact=true**；FIRST批准真实输出exit0，SECOND独立待确认后取消；不能声称每次输入都正确。
- `mixed-selection-forward-paste.webp` / `mixed-selection-reverse-paste.webp`：真实PTY+AI正反拖选，粘贴到命令栏未执行；请求/思考/AI命令/实际PTY/结果按阅读顺序，排除按钮。不是隐藏协议内容也参与选择的证据。
- `history-120-output.webp` / `history-120-drag-selection.webp` / `launch.log`：120真实历史行，max_y=2083、overflow=true；**不是按住边缘静止数秒的桌面证据**。computer drag立即mouseup，未无界重试。
- `sleep60-clear-screen-attempt.webp`：busy期间raw Ctrl+L显示`^L`、未清屏；**未验证toolbar清屏项目的disabled状态**，二者不可混写。`sleep60-interrupted-restored.webp`：Ctrl+C exit130恢复。
- `pending-custom-close.webp` / `launch.log`：两个tab关闭各自`cancel_ai=true close_unapproved_slot=true disconnect_requested=true`，父确认无残留native。


## 161003初交历史记录（随后真实GUI结论见上节；以下待验是初交时状态）

本轮重新实读两张权威参考 `approved-terminal-design.jpg` / `user-terminal-actual.png`，不是沿用误发DiskTree图。继续同一浅色连续终端主线，**没有新Page、云服务/数据库能力、目录浏览/切目录、真实SSH/22、生产/Windows、IME/系统修改或发布**；没有自行启动GUI，没有截图替代渲染。只把这一最终整合候选交给父实拍，不把内部编译当新GUI轮次。

### 本轮落实与真实数据来源

| 元素 | 真实实现，不是画上去的假按钮 |
|---|---|
| 紧凑toolbar图标/菜单 | 新`terminal_toolbar.rs`调用真实GPUI Button、SVG Icon与原生PopupMenu/DropdownMenu；24px实际hit、mode两项明确选择、当前本地模拟/未配置状态菜单、审批保护状态、连接/断开、复制选区、粘贴、复制cwd、Readline Ctrl+L清屏、滚至底部。Escape/上下/Enter/外点关闭由组件处理，Root不把菜单键转投PTY；关闭菜单后的粘贴快捷键保留 |
| 菜单是真操作 | 模式改该tab的input mode并还焦；模型改当前进程`ai_use_mock`，影响后续请求（有任一tab执行/待确认时禁切），未配置即UnconfiguredProvider，不调用外部模型；没有云列表/假隐私开关/自动批准。复制用真实选区/路径，粘贴仍不自动提交；清屏只在可信idle无pending时写Ctrl+L，不删除history，busy/TUI禁用；文件入口明确disabled+tooltip |
| 活动栏/导航/footer | 对齐40px活动栏、248px会话侧栏、30px一体titlebar、28pxtoolbar、22pxfooter，未机械按截图放大。终端可用，其余模块显示disabled迁移状态而非假模块；树仍基于实际native tabs，状态/计数/选中/折叠不虚构host。footer来自实时session数、PTY/AI状态、mode及对应输入缓冲字数；UTF-8是实际VT编解码。**没有实时locale报告，明确显示locale未知**，不把spawn设置的LANG当运行中监测数据；没有假3/92/时钟/CPU |
| shell/cwd/几何 | 启动shell标签是本夹具实际`/bin/bash`，OS为本进程同机夹具平台；不是前台进程监控或远端推断。cwd只取该会话OSC7（无则未知），点击只复制，不浏览/切目录；cols×rows来自该PTY实际resize状态 |
| 真彩色prompt | 夹具shell rc里的PS1用Readline安全的`\u@\h`绿、`\w`蓝与SGR0 reset，用户名/主机/pwd来自实际shell；不是假overlay或写死dev@linux。OSC7使用实际HOSTNAME/PWD；保留OSC133 D/A/C，末尾补B界定PS1。tracker只捕获A/B间真正渲染的PS1，匹配这个精确前缀，Busy/Unknown/alt仍拒绝AI；最多合并8个画面行处理prompt/input软换行 |
| 输入确定性 | 实际已知typed/clipboard buffer不会被延迟的半截PTY echo截短；中文11字仍为33bytes完整句。新增碎片化A/B、34列换行、ANSI reset、部分echo与Busy/Unknown/alt门闩测试。真实PS1变化后，旧live等待器硬认`mvp$`曾超时，现改为精确捕获的bare PS1；**没有放宽mock句匹配**，mock/http/propose源hash与152017相同 |
| PTY+AI统一选区 | `DocumentSelection`在同一有序键空间存PTY cells与**实际StyledText/TextLayout**；使用真实paint bounds/index命中、UTF8字节边界和真实高亮，不把AI文本塞成假VT、不提供整页copy代替拖选。主流覆盖请求、思考状态/展开正文、提案命令/历史状态、compact结果summary与PTY；按阅读顺序正反复制，跳过按钮与未展开协议。每tab独立，结构变化剪掉旧PTY键，保留GPUI可能缓存的live叶子geometry |
| 持续视窗外拖滚 | drag保存实际pointer/viewport，30ms timer持续按24px边缘区有界加速并修改真实ScrollHandle、重命中选区；鼠标不再移动也会滚。全窗口capture监听move/up，mouseup/丢失按钮/切tab取消；inactive/busy/TUI不继续document拖滚。全屏VT使用自己的选区/复制，不优先复制旧document范围；Ctrl+Shift+C无选区不降级SIGINT，Ctrl+C仍给PTY |
| 字体/留白/对齐 | 保留12px DejaVu Sans Mono、17px行高/实际cell宽、CJK两格与软换行源；新增真实SGR bold/italic/underline/strike映射并按style切run，不改变列宽/光标。保留蓝24px主按钮、浅蓝思考、绿色approval、自然宽code与紧凑蓝退出码结果；footer去掉多余第二flex spacer，不截掉有用状态来装留白 |
| 已验路径保护 | titlebar.rs、window_layout.rs、X11最低hint vendor、terminal_document/session、result语义及精确mock源码核hash未动；titlebar控件/hover四态、compact结果收展、最小hint回归继续过。`shell/chrome`只去掉footer冗余spacer；本轮不宣称重新做过152017全部真实WM行为 |

### 源码/真实GPUI输入回归与证据边界

- `terminal-complete-native-tests.log`：38 native测试通过。其中菜单使用生产Root和真实popup，三档终端pane宽512/736/976检24px hit/按钮范围，真实鼠标打开、方向/Enter选择mode/本地模型配置、Escape/外点关闭及disabled不动作；不是只测enum。
- 同日志的`real_shaped_text_and_pty_selection_copy_order_and_timer_scroll`真的layout/prepaint/paint：实际PTY renderer（含字体属性）+思考/中文/命令/结果TextLayout；正反向真实鼠标拖选读序准确，按钮不入copy；固定边缘pointer推进测试时钟反复tick，**真实scroll offset连续变化**，mouseup后不再变化。NativeApp共用SelectionScope/edge_tick，tab取消/foreground门闩在生产controller保留。
- 原GPUI Pending/Executed/Cancelled/Disabled、primary实际24px、hover/press/focus、compact结果展开180px/收起24px、titlebar控件/拖动分离回归仍通过；这些是TestPlatform真实构造/paint/input，**不等于本候选桌面GPU或视觉验收**。
- `terminal-complete-services-tests.log`：85服务测试串行通过，含新彩色PS1分段/窄列/reset/完整输入门闩、真实本地PTY两模式多步审批/取消。`terminal-complete-build.log`规定stable1.99.1 / target-rs199 / -j1 / CARGO_INCREMENTAL=0 / RUSTFLAGS=-C debuginfo=0生产构建通过；旧warnings仍存在。
- 精确独立binary隔离selftest：**EXIT0，已观察实际进程退出**，日志`terminal-complete-161003-self-test.log`，HOME `/tmp/omnipanel-native-terminal-complete-selftest-161003`。日志保留各自session/request的11chars/33bytes exact、IR/本地HTTP FIRST真实result/exit0→SECOND单独审批/取消，不把fixture包装成真实模型。
- **本候选真实GUI未开始**；143829混选前纯PTY复制/reflow、145842compact/titlebar、152017最小窗口的实拍仍只归属于原binary。不会把自动回归或旧图片算作本候选视觉100%。

### 已明确保留的限制，不能掩盖成100%

1. 主流混选覆盖上述实际正文；执行详情/协议披露是辅助工具区，未并入本次统一富文本选区；隐藏内容不会被copy出来。极大历史未虚拟化，复杂TUI转回primary/极端超长prompt等尚未穷尽。
2. 参考图片无法证明具体字族/字重；本机字体与中文fallback、图标stroke/像素级基线/留白仍需**新binary实拍核准**，不能在源码里自评逐像素100%。高级double/curly/dotted underline目前映射单下划线，blink等未完整覆盖；这不是完整xterm属性兼容宣称。
3. 模型配置为本进程本地模拟/未配置两项，重启仍由启动ENV决定；不持久化key或接外部AI。参考真实模型语义总结没有伪造，当前只给真实exit/输出的机械结果。文件及其它未迁移模块disabled，完整主机分组编辑不在本终端slice；locale无会话报告就未知。DiskTree仍未加入。
4. q粘贴中文+Enter后仍未解（Ctrl+C恢复），HTTP并发偶发空capture照旧；真实云模型/IME/生产连接是独立能力未验，**不是上述字体/交互差距的借口**。

### 唯一交付GUI候选 / 启动

- `/workspace/omnipanel-native-mvp/dist/omnipanel-native-terminal-complete-161003`
- SHA256 `18853c5c778580c2dfb463ff99f0c30d6b6c860d8349edc176eb8920b5b30b69`
- mtime **2026-11-12 16:10:03.951772083 +0800 (Asia/Shanghai)**，198632728 bytes，独立inode/nlink=1，原152017 hash/mtime未变。
- `terminal-complete-artifact-161003.json`含源摘要/改动范围/自检状态；未打包/提交/推送/发布。内部160618仅编译预检，未GUI交付，旧文件保留不删。

```bash
OMNIPANEL_NATIVE_BIN=/workspace/omnipanel-native-mvp/dist/omnipanel-native-terminal-complete-161003 \
OMNIPANEL_NATIVE_HOME=/tmp/omnipanel-native-terminal-complete-gui-161003 \
OMNIPANEL_NATIVE_AI_MOCK=1 OMNIPANEL_NATIVE_FIXTURE_INPUT_TRACE=1 \
GPUI_X11_SCALE_FACTOR=1.5 OMNIPANEL_NATIVE_CLIENT=1024x576 \
/workspace/omnipanel-native-mvp/scripts/run-omnipanel-native.sh
```

同一桌面默认尺寸比较：删除`OMNIPANEL_NATIVE_CLIENT=1024x576`，HOME另用`/tmp/omnipanel-native-terminal-complete-default-161003`；由既有fit策略适配可用桌面，而不是请求超屏1280×800逻辑client。canonical是1024×576逻辑/scale1.5，另核1280×800桌面适配，不直接按raster截图像素判client。

### 父真实桌面验收（最多5项，不由executor自启GUI）

1. **两档布局/参考对照**：canonical及默认fit各一张；一体titlebar无第二系统条，活动栏/真实会话树/tabs/toolbar/footer层级清楚，输入/发送/状态同屏。看蓝24px矩形主按钮、绿边/浅蓝条、mono彩色真prompt，不把字体/图标主观接近当像素100%。
2. **真实菜单**：mode菜单方向/Enter选择命令栏与直通，Escape/外点关闭；模型选未配置再选本地模拟，重新打开checkbox反映实际状态。三点“终端操作”内复制/粘贴/复制cwd/清屏/到底有作用，清屏后真实history仍可回看；文件/未迁移模块disabled有说明，安全菜单不提供自动批准。不要对关闭菜单后的Enter发生PTY/AI重复投递视而不见。
3. **双模式精确链**：文件`/workspace/omnipanel-native-mvp/terminal-exact-input.txt`正文Ctrl+A/C（文件本体11字/33bytes、无LF），经三点操作→粘贴，或命令栏正常粘贴；paste不提交。各自Enter后日志route/accepted 11/33 exact，FIRST批准→真实PTY FIRST/exit0→紧凑blue结果/details收展→SECOND独立pending取消未写。两tab/request归属独立；若剪贴板带LF，允许dispatch12/34而提交11/33，不伪报所有stage都exact。
4. **混选+真正持续拖滚**：展开可见思考，从PTY跨思考/命令/结果正向及反向拖选Ctrl+Shift+C，只paste到命令栏核文本顺序/中文/无按钮/隐藏协议，不提交。用真实shell `for ((i=1;i<=120;i++)); do printf 'HISTORY%03d\n' "$i"; done`产生长历史，按住选区拖到内容区下缘/外侧并保持pointer静止2–3秒，offset连续变化、footer仍在；松手停止、切tab不串选区。不用空短内容转滚轮替代此项。
5. **稳定路径窄回归**：sleep忙碌时清屏禁用、原样Ctrl+C恢复；本窗口角拖最低仍800×576（桌面足够时）且title/footer fit；最后在未批准FIRST pending用custom X关闭，核三安全日志/本窗口正常退出。q不列通过，不关闭其它bot窗口，不扩成云/IME/远端测试。

## 152017历史实机归档：152017最小尺寸 / Client标题栏主项真实通过（2026-11-12，Asia/Shanghai）

**本次只更新这份文档、README与验收矩阵；没有改code/build/GUI/Page/产物或打包。** 已读 `/workspace/verify-shots/minimum-152017/pending-first-exact.webp`、`actualsizes.log`、`run.log`。152017的最小尺寸与custom close已从“待probe”更新为**此次实机主项通过**；不扩大为整个产品或逐像素设计100%。

### 实际窗口/WM证据及边界

- X11 root为1920×1200 device，GPUI scale1.5；截图是1280×800 raster view，**不能用截图像素直接充当逻辑client尺寸**。actual=Client，WM frame extents为0，无第二条系统标题框。
- actualsizes.log记录实际WM minimum hint **1200×864 device**，与run.log `effective_min800×576 logical`一致。
- 实测initial **1536×864 device→1024×576 logical**；下右角中途 **1290×864→860×576**；继续拖到更小并释放后 **1200×864→800×576**。真实WM尺寸与新minimum完全吻合，画面稳定，titlebar/footer在屏内；这是新的真实验收，不是从源码/模型推断。
- 底边/右边各自在已测800×576处尝试越界再释放，画面和layout log没有改变；**没有分别保存两次释放后的独立xwininfo读数**。保留此证据边界，不补造测量。恢复prompt展示宽度时WM为1520×864→1013.3×576。
- 首尝试实际输入仅10字、OTHER提案未批准便custom X安全关闭；不计作精确输入通过。纠正后的clipboard记录12chars/34bytes（完整句+尾部LF），Enter route / accepted实际为**11chars/33bytes、exact_standalone=true**，得到FIRST pending；没有批准、没有执行。本轮**不重新声称FIRST真实执行或第二提案GUI已验**；那些证据属于143829/145842。
- 精确FIRST pending时custom X：`cancel_ai=true close_unapproved_slot=true disconnect_requested=true`；父确认没有残留native进程。关闭主项通过，无未批准执行。

源证据目录还含 `initial-client.webp`、`minimum-corner-released.webp`、`minimum-bottom-released.webp`、`minimum-right-released.webp`；主要可复核事实以actualsizes.log与run.log为准。已存在的build artifact JSON描述的是构建时状态，不因本次文档归档重写；最新GUI结论以本节为准。

### 对认可设计：已经实现的结构与交互

| 认可设计元素 | 当前实现 / 对应真实证据 |
|---|---|
| 浅色连续terminal，而非巨型黑VT+下方大AI卡 | 白底真实等宽VT，真实PTY prompt/history与思考/审批/结果按Tab时序连续流；busy/TUI仍独占stage。此前各轮对应实拍保留，不用装饰prompt/伪造输出 |
| 一体标题栏/会话tabs/窗口按钮 | identity、会话header、真实tabs同一行，未叠加系统标题框。145842实机drag、max按钮、双击max/restore、min→任务栏restore、角resize、close通过；152017确认Client与close、补齐minimum实测 |
| 层级与紧凑chrome | 窄活动栏、实际会话树折叠/选中/状态点/计数、受限tab宽度、紧凑toolbar/footer；没有捏造参考中的Windows主机、多远程连接或模型名 |
| 蓝按钮 / 淡蓝思考 / 绿审批 / 等宽code | 真GPUI 24px主按钮、浅蓝思考条、清楚绿边与自然宽code已在143829及后续图实拍；hover重复注册panic已修且渲染回归保留 |
| 紧凑蓝结果而非大块重复输出 | 145842真实output/exit0后默认一行机械状态；完整已存capture/reply在“执行详情”展开/收起，不在主流重复preview，不伪造模型语义总结；审批和PTY原文保留 |
| 有界滚动与固定底栏 | 152017的800×576真实最小client内title/footer完整；140519有120行真正overflow长历史滚动/非底端底栏证据。**本次短内容不是新的长历史滚动验收** |
| 可信输入、审批与Tab归属 | 143829双模式11/33→FIRST真实结果→SECOND独立取消、两tab历史/模式隔离、输入清空/pending Enter不重发已有GUI证据；152017只补精确FIRST pending与安全关闭 |
| PTY跨块复制与历史reflow | 143829实机48/48跨PTY块复制仅paste、不执行；99→31→99列END保留。源码未变，但不冒充152017本轮重跑过，也不扩大为AI正文混合选择 |

### 明确尚未完成的设计元素（不是“云/IME没测”的替代说法）

1. **工具条尚非参考完整icon/menu结构。** 当前仍以连接/模式/复制/粘贴等文字按钮与chips为主；参考的完整图标组、安全/隐私模式下拉、模型配置/选择菜单、右侧文件快捷入口未全部实现。cwd只读禁用展示；模型是诚实的“本地模拟模型/模型待配置”label，不是已做完的模型选择器。这是具体UI/交互差距，不仅是模型网络未验。
2. **活动栏/会话树不是完整产品导航。** 当前只提供真实终端/数据库入口，以及实际native tabs的一层测试分组、计数与状态；参考整列其它模块入口、通用任意多级主机/分组编辑管理未实现，未画假可用按钮或虚构host补图。这些是参考中未纳入本窄slice的元素，不能拿当前两个入口称完整复刻；也不意味着重新加入误发DiskTree要求。
3. **提示符的真实视觉仍有差别。** 夹具当前真实shell prompt是朴素`mvp$`，没有实现参考中绿色user@host/蓝色cwd的真实PS1呈现；没有用绘制装饰假prompt冒充。这属于可见设计差距，与cloud/IME无关。
4. **连续流统一选区还不完整。** 纯PTY块可跨块选择复制，但PTY+AI卡正文混合富文本选择、拖出viewport自动滚动仍未实现；这是终端交互完成度缺口。
5. **字体/图标/细部尚未逐元素核准。** 已有具体DejaVu Sans Mono/中文fallback，但不是已证明与参考同一字族/字重/基线；部分AI/header标识仍是文字而非参考全部徽标图形，footer右侧快捷图标/chips也未齐。ANSI粗体/斜体等字体属性未完整映射；不能声称字体/留白/图标达到逐像素100%。这部分区分“明确缺少的元素”和“尚无最终核准的细节”，不臆断参考字体名称。

### 独立的运行能力/兼容性边界

真实云模型、IME与生产SSH未验证/未接触，**它们不是上面设计差距的解释或借口**。真实模型语义总结没有实现；当前只提供真实exit/输出的确定性结果，不冒充模型总结。另有中文paste+Enter后top的q退出问题（Ctrl+C能恢复）、HTTP并发偶发空capture、极大历史性能与复杂TUI场景未穷尽。这些与视觉差距分列，不合并成“其余都100%”。

### 最终现存产物与启动（没有新构建）

- binary `/workspace/omnipanel-native-mvp/dist/omnipanel-native-minimum-152017`
- SHA256 `05174d99f40f5e8467cd0876d5869ce793b2688a84258824fc7e9dc8c8a0f3f1`
- mtime **2026-11-12 15:20:17.804732597 +0800（Asia/Shanghai）**；197934312 bytes；未变。默认仅本地fixture+明确本地模拟AI，绝不正式~/.omnipd/正式keyring或真实SSH/22。

```bash
OMNIPANEL_NATIVE_BIN=/workspace/omnipanel-native-mvp/dist/omnipanel-native-minimum-152017 \
OMNIPANEL_NATIVE_HOME=/tmp/omnipanel-native-final-152017 \
OMNIPANEL_NATIVE_AI_MOCK=1 GPUI_X11_SCALE_FACTOR=1.5 \
OMNIPANEL_NATIVE_CLIENT=1024x576 \
/workspace/omnipanel-native-mvp/scripts/run-omnipanel-native.sh
```

这里保留已认可对照viewport1024×576；要按本桌面可用区域自适应可去掉`OMNIPANEL_NATIVE_CLIENT`，不改系统scale/WM。需要诊断日志时另显式加`OMNIPANEL_NATIVE_FIXTURE_INPUT_TRACE=1`。本轮归档结束，不新增实现/构建/GUI/Page/打包/发布，不触正式Windows/云/IME或其它bot进程。

## 152017初交记录（随后min/close实机通过，以上节为准）

**以下保留初交记录：145842自定义标题栏/紧凑结果已过，当时唯最小高度失败；152017只修该点，随后实机minimum/close已通过，见文首。** 没有自己启动GUI或Shell操纵桌面。

### 145842真实验收归档：过什么、失败什么

已实读 `/workspace/verify-shots/result-titlebar-145842/` 中 `result-first-second-pending.webp`、`first-output-details-expanded.webp`、`titlebar-minimum-probe-small.webp`与`launch.log`。
- 实机为X11 **actual=Client**，没有第二条系统框；父实际验过drag/max按钮/双击max-restore/min→任务栏restore/corner resize/custom close。稳定max client1280×772.7，restore1024×576。此前“当前WM是否支持Client”的不确定项已由该binary实机消除。
- FIRST精确11字/33bytes批准得到真实PTY output/exit0，默认紧凑蓝色状态行，没有重复preview或大空白；详情展开/收起；SECOND独立pending取消未写。是真GUI，不是拿自动模型测试替代。
- 另一个新请求pending时custom X关闭：log `cancel_ai=true close_unapproved_slot=true disconnect_requested=true`，父确认无残留。log为RequestId(2)/turn3 FIRST pending；不将其误写成第二步已执行。
- **唯一此次新失败：** 预期effective min800×576，但边拖到了client816.7×458，后续还见1013.3×571.3。footer依然在client内，不代表最小窗口约束通过。该项不能忽略或用内容min-height掩盖。

### 确定根因：X11 WM_NORMAL_HINTS漏乘scale，非Root flex或关闭门闩

已核对实际使用的GPUI0.3.12：
1. WindowOptions.window_min_size经WindowParams以**逻辑像素**传给backend。旧canonical确实传800×576，不是没设置。
2. `gpui-pre-linux/src/linux/x11/window.rs:788`却直接 `f32::from(size.width/height) as i32`写ICCCM **device-pixel** size hints，没有乘X11Window的实际scale_factor。1.5倍时旧hint仅是**800×576物理**，相当于533.3×384逻辑；816.7×458完全符合这个错误hint，所以WM正常允许它，不能笼统说WM不听min。
3. 同backend的resize/set_bounds已有逻辑↔物理转换；CSD Root的start_window_resize只是通过EWMH `_NET_WM_MOVERESIZE`让WM拖动，信任这些hints。Root的20逻辑px shadow与`_GTK_FRAME_EXTENTS`本来已经乘scale；set_client_inset不修正minimum hints。Div加min-height只能让内容溢出，无法阻止X11窗口变小。
4. Wayland的xdg_toplevel.set_min_size本来就接受逻辑尺寸，**不应套用X11乘法**。

### 修法与边界：在唯一错误写入点修正，不产生resize反馈

继续用supported WindowOptions minimum与GPUI Root边角resize，不在render/bounds observer里反复`window.resize`，没有新增drag替身/窗口尺寸反馈环，没有改WM或系统设置。

由于当前GPUI公开Window接口没有runtime set-min-size，而在app层猜backend/预估scale会误伤Wayland，采用本副本既有`[patch.crates-io]`机制：将**已安装的Apache-2.0 gpui-pre-linux0.3.12**原样复制到 `crates/patches/gpui-pre-linux-0.3.12`，保留LICENSE-APACHE和UPSTREAM-SHA256。
- 唯一functional SDK修改：X11写hint时，使用backend已知的**实际**scale_factor，`ceil(logical * scale)`。本机目标800×576、scale1.5即写**1200×864物理**，向上取整避免fractional scale漏一个物理像素。
- `src/linux/x11.rs`只注册同目录pure helper；`window.rs`调用helper并在原trace开关下记录actual logical/device hint。其它upstream文件SHA逐个相同，Wayland与所有window controls/move/resize/close实现未改。没有改Cargo registry缓存、系统GPUI库或正式checkout。
- `terminal-minimum-dependency.log`证明生产构建实际选中该本地path，不是写完patch却没链接。
- App启动fit统一为**逻辑viewport最小800×576**，不再被人为较小的canonical偏好降低。若真实desktop不足，按GPUI visible bounds预留原16px横向/72px纵向安全空间，整数向下得到available；minimum逐轴取preferred与available之小，initial夹在minimum和available之间。例：真实640×480桌面→actual minimum624×408，不超屏。启动log明确记录effective_min/available/initial。
- 当前1280×800实机：available1264×728，min800×576，canonical initial1024×576。定义单位与旧`[shell-layout] client=...`一致，含CSD外围而非内部Div高度。显示器热插拔/运行中DPI变更不是此次已实测范围，不额外宣称已支持。

### 自动回归与独立产物

- native36通过：直接编译**生产X11 writer调用的同一helper源文件**，检1/1.25/1.5/2/2.5与fractional ceil，复现旧hint为何允许458高度；fit含800×576、较小请求不降min、真正小桌面不超屏。
- 原真实GPUI hover四态、紧凑结果收展、标题栏control/drag/focus回归均保留且通过。**这些仍不证明真实WM已按新hint夹住边界。**
- 规定stable1.99.1/target-rs199/-j1/CARGO_INCREMENTAL=0/RUSTFLAGS=-C debuginfo=0生产build通过；`terminal-minimum-native-tests.log`、`terminal-minimum-build.log`、`terminal-minimum-dependency.log`。精确独立binary隔离selftest EXIT0（`/tmp/omnipanel-native-minimum-selftest-152017`），见`terminal-minimum-self-test.log`。没有扩展其余GUI复测。
- binary `/workspace/omnipanel-native-mvp/dist/omnipanel-native-minimum-152017`；SHA256 `05174d99f40f5e8467cd0876d5869ce793b2688a84258824fc7e9dc8c8a0f3f1`；mtime **2026-11-12 15:20:17.804732597 +0800 (Asia/Shanghai)**；197934312 bytes，独立inode 556602、nlink1。`terminal-minimum-artifact.json`含完整摘要及patch范围。
- 145842/143829/142335/140519/round15全部hash/mtime未变。titlebar.rs、结果/hover组件、VT、selection/reflow、输入/审批/services源码保持上一产物摘要；app变动仅启动minimum/fit配置与日志。初交时新产物GUI未开始；随后152017 minimum/close真实GUI结果见文首，其它旧binary证据不扩写为新产物全部视觉绿。

### 初交最小probe脚本留档（现已执行；实测边界见文首）

```bash
OMNIPANEL_NATIVE_BIN=/workspace/omnipanel-native-mvp/dist/omnipanel-native-minimum-152017 \
OMNIPANEL_NATIVE_HOME=/tmp/omnipanel-native-minimum-gui-152017 \
OMNIPANEL_NATIVE_AI_MOCK=1 OMNIPANEL_NATIVE_FIXTURE_INPUT_TRACE=1 \
GPUI_X11_SCALE_FACTOR=1.5 OMNIPANEL_NATIVE_CLIENT=1024x576 \
/workspace/omnipanel-native-mvp/scripts/run-omnipanel-native.sh
```

1. 保存新launch.log，核 `effective_min=800×576`、initial1024×576、`actual=Client`、scale1.5；新 `[gpui-x11-min-hint]` 应报告 `wm_normal_hints_device_min=(1200, 864)`。这是实际X11写入路径的trace，不是fixture猜测。
2. 用真实鼠标拖**底边**尝试降到旧458高度；再拖**右边/右下角**尝试低于800宽/576高。保持拖动后松开，最小client应稳定≥800×576（按GPUI log，不把可见阴影内沿当viewport），不得反复跳回抖动；titlebar/input-send/status同屏。拍一张边界图并保留尺寸log。若仍能低于min，明确失败，不靠内容样式遮住。
3. 连接自己的本地夹具，将公开文件11字生成FIRST pending即可，**不必批准或重跑整链**；点custom X，核Close及`cancel_ai=true close_unapproved_slot=true disconnect_requested=true`、正常退出且没有pending命令执行。不要关其它bot窗口/进程。

此次没有要求重新广测所有titlebar/结果/复制/reflow。145842已过证据保留；152017初交时待上述两项真实GUI；现已完成，见本文最上节（底/右边独立WM读数边界保留）。q/IME/真实模型/混合AI选择/HTTP并发偶发等已知缺口照旧，不能说100%。Windows/prod/云/IME安装/DiskTree/发布全部未触。

## 145842初交归档（当时min失败，现已于152017实机通过）

**本节保留145842初交时记录；随后该binary标题栏与结果GUI已过，仅min失败，以上节实拍归档为准。** 本轮只改结果呈现与用户新增t40u标题栏；没有改VT、selection/reflow、输入路由、mock matcher、逐步审批或正式数据。旧独立binary未覆盖。

### 143829已实拍的真实基线（只属于该binary）

已读 `/workspace/verify-shots/hover-fix-143829/step2-first-output-second-pending.webp`、`step4-external-first-output-second-pending.webp`及`app.log`：
- 直通tab-1/RequestId(1)、命令栏tab-2/RequestId(2)，两模式文件11字33bytes各stage exact=true；FIRST批准取得真实PTY输出/exit0，SECOND独立pending后取消未写。父确认两个tab/计数/模式历史独立，成功提交清空，pending时Enter不重发。
- 蓝色主按钮24px、清楚绿边、浅蓝思考、等宽code均已实拍；重复交互无panic。**不再把这些稳定路径列待验或改实现。**
- 父另实测 `/workspace/verify-shots/hover-fix-143829-interactions/`：两PTY块COPY-A-123/COPY-B-456跨块拖选Ctrl+Shift+C→commandbar仅paste不执行，48chars/48bytes（栏内换行显示空格）；公开中文文件11/33 exact=true仅paste不提交。WIDE-%0100d-END实际99→31→99列，END保留且不混下个prompt；恢复client1025×576、status_in_client=true，无panic。
- 交互证据：`cross-block-selection.webp`、`cross-block-commandbar-paste.webp`、`narrow-reflow.webp`、`restored-width.webp`、`app.log`（本轮已读paste/narrow/restored图及log）。**不是混合AI正文选择通过，也不是长历史滚动测试。** 长历史只引用140519已实滚120行的旧证据。

### 结果块收敛：不重复PTY文本，不伪造语义总结

已对照用户认可设计与143829实拍。约110px结果块来自：summary + 3行output_preview（捕获中又含命令/空行）+单独debug按钮，外加左蓝线/内距；PTY流已经含同样真实命令输出，造成第三遍命令/第二遍输出。

现在默认只有一行蓝色机械状态，例如 **“命令已完成 · 退出码 0”**；非0准确显示“命令执行失败 · 退出码 N”，捕获截断如实标识。没有真实result时不编造成功/exit。不是模型语义总结，不谎称cargo/test通过。
- 删除默认重复preview与左蓝竖线/缩进，不删除任何真实PTY/history/审批卡或原始result数据。主流不再出现“调试记录”。
- “执行详情 ▸”在同一行右侧，24px真实hit；默认不构造详情正文、不预留大空白。结果文字对齐审批卡外沿，12px文字/17px行高、上下各4px；collapsed实测组件内容24px（含外margin占流32px），必要窄宽可自然两行。
- 点击展开才显示有层次的“命令 / 执行状态 / 终端输出捕获 / 回复记录（原文）”。保留完整**已存储**capture和reply，取消旧1800字二次静默截断；原capture若上游已截断仍准确注明，不称拥有无限原始协议。展开区180px有界可滚，收起恢复紧凑高度。
- 详情状态、scroll id、按钮id显式绑定实际TabId+turn index，继续读取该session真实turn；不创建/重发AI请求，不写PTY，动作后仍恢复原有终端焦点。

### 新增自定义标题栏：真实GPUI与Linux能力边界

`WindowOptions.window_decorations=Client`、transparent titlebar/background、app-owned drag；**不是保留系统框再画一条假框**。`titlebar.rs`使用真实GPUI Button和window API：
- 应用原有identity标、会话header、原有真实tab row与右侧控件整合为**同一30px行**。旧sidebar logo/header与workspace tab row移入此行，不新增第二行标题或重复tabs。
- 最小化`minimize_window`，最大化/还原`zoom_window`（图标由`is_maximized`切换），关闭`remove_window`。控件34×30px，组件拥有唯一hover/active/focus状态，关闭有明确浅红hover；保留原tab select/close/new逻辑。
- logo/空白区域鼠标按下后位移阈值3px调用`start_window_move`；双击调用zoom。tabs/header交互区阻止drag冒泡，控件不在drag祖先内，按钮不会同时触发拖动。松键后不保留drag门闩。
- resize边/角由已初始化GPUI Root的`WindowBorder`处理，真实调用`start_window_resize`；最小尺寸仍由WindowOptions交给WM。还原几何由WM保存，不自写猜测坐标。
- Root现在相对**GPUI Root已扣除CSD shadow/border后的有界surface** `.size_full()`，不是拿更大的OS viewport显式撑高。标题栏/工具条在上、commandbar/status钉在inner surface底部，防止CSD增加20px shadow inset后再次把footer挤走。新GUI需确认scale1.5几何，不能沿用旧截图当新结果。
- 点关闭与WM外部关闭（如Alt+F4）都先取消本窗口tasks/AI token、close_unapproved审批slot、abort对应capture，再走现有disconnect_session；绝不因关窗批准pending。最后一个本应用窗口关闭才退出event loop。`native-window-close`只记录tab/request和安全动作布尔值，不记录秘密内容；未新增会话持久化承诺。

**具体平台限制，不伪造支持：** 已读installed GPUI0.3.12 Linux实现。X11使用MOTIF去decor、EWMH move/resize/maximize及WM_CHANGE_STATE最小化；但GPUI要求compositor与GTK frame extents支持，否则会强制fallback Server。Wayland走xdg-decoration协商与toplevel move/resize/min/max，WM也可拒绝/缺某项。启动`[native-titlebar] requested=Client actual=... controls=...`报告实际结果；Server回退时隐藏重复自定义window controls并如实标“系统边框”。**若新实机仍出现系统外框，即自定义标题栏验收未过，不称完成。** 本轮没有自启GUI，不能预先证明当前WM最终授予Client；不改系统WM配置或私调X11绕过GPUI。

### 自动证据范围 / 独立产物

- `terminal-result-titlebar-native-tests.log`：34项通过，保留原真实GPUI hover四态回归。
- 新真实GPUI draw测试：成功exit0/失败exit7结果，collapsed实际24px、默认无详情子树，展开500行capture+reply的180px滚动viewport，再收起无空白；纯投影另检完整文本末尾与截断标记未丢。
- 自定义标题栏真实layout/prepaint/paint：30px行与34×30控件完全在内；hover/press/release/focus不panic；control只dispatch对应动作不触发Move；drag与doubleclick各dispatch一次；还原图标态也渲染。**TestWindow的minimize/zoom未实现，因此测试只记录真实控件的action-dispatch，不声称headless已执行WM最小化/最大化/还原/关闭。**
- `terminal-result-titlebar-services-tests.log`：83串行通过；`terminal-result-titlebar-build.log`：生产feature构建成功；exact binary隔离selftest EXIT0（`/tmp/omnipanel-native-result-titlebar-selftest-145842`），见`terminal-result-titlebar-self-test.log`。这些不是新GUI通过。
- binary `/workspace/omnipanel-native-mvp/dist/omnipanel-native-result-titlebar-145842`；SHA256 `4b9fdb1d49e2b45665cc65cc25039a8aea04e2fed3d03a16b11dc49bad6fe085`；mtime **2026-11-12 14:58:42.925481053 +0800 (Asia/Shanghai)**；197932864 bytes，独立inode 556601、nlink1。
- `terminal-result-titlebar-artifact.json`包含摘要、变动范围与证据边界；143829/142335/140519/round15旧hash/mtime逐个检查未变。无Windows/prod/云/IME/DiskTree/发布操作。

### 父直接启动与最小实拍脚本（本轮不自己GUI）

```bash
OMNIPANEL_NATIVE_BIN=/workspace/omnipanel-native-mvp/dist/omnipanel-native-result-titlebar-145842 \
OMNIPANEL_NATIVE_HOME=/tmp/omnipanel-native-result-titlebar-gui-145842 \
OMNIPANEL_NATIVE_AI_MOCK=1 OMNIPANEL_NATIVE_FIXTURE_INPUT_TRACE=1 \
GPUI_X11_SCALE_FACTOR=1.5 OMNIPANEL_NATIVE_CLIENT=1024x576 \
/workspace/omnipanel-native-mvp/scripts/run-omnipanel-native.sh
```

canonical这里是**请求的GPUI窗口viewport1024×576**；CSD shadow/border属于外层，实际可见content应读新log/截图，不把整屏机械拉伸对参考。桌面默认适配去掉`OMNIPANEL_NATIVE_CLIENT`，另换新HOME。

1. 首先核`actual=Client`且没有系统“OmniPanel Native”第二条框，identity/会话/tabs/min/max/close同一行；窗口按钮无裁切。若Server回退直接记录标题栏未过，不通过系统配置补救。
2. 从原公开文件正文复制11字，任一模式FIRST批准→真实history输出/exit0→SECOND pending。代表图应只有一个紧凑蓝状态行+“执行详情”，无重复preview/左蓝竖线/调试记录/约110px空白，审批历史与PTY真实输出仍在；SECOND取消不写。
3. 展开执行详情，核对应FIRST命令、实际exit/capture、原文分组可看可滚；收起恢复24px内容行，无请求/PTY新动作。exit7失败状态本轮有真实GPUI构造回归，**未新做GUI真实失败命令验证**，不能捏造截图通过。
4. 实际拖空白标题区；双击最大化，再点还原，核恢复几何/内容/底栏；最小化→任务栏恢复；再用边/角resize检查最小尺寸及1280×800@1.5 input/send/status完整。控件点击不拖动、不切错tab，操作后原会话/审批内容保留。保存标题栏和footer同屏图、log。
5. 最后可在SECOND仍pending时按X关本应用窗口，核`native-window-close close_unapproved_slot=true`及无SECOND执行、正常退出；这是新关闭路径的真实GUI验收，不能拿headless action计数代替。不要关闭其它bot窗口/进程。

### 当前remaining（不把产品缺口挤成假全绿）

新145842结果观感/详情真实GUI、当前WM授予Client与拖动/最小化/还原/边角resize/关闭安全实拍仍待父验收；143829已过的纯PTY跨块复制/reflow只归档该binary，新合并产物也仍须后续GUI确认无回归。混合AI正文selection/拖选自动滚动仍未完整；q中文paste后退出问题、IME/真实模型、并发HTTP偶发照旧。不存在“100%设计已完成”的结论。

## 142335 FIRST 提案渲染崩溃：单点修复与真实 GPUI 无桌面回归

**历史交付记录：142335 GUI失败；143829初交时只有以下无桌面证据，随后真实GUI已过，见最上节。本节保留当时边界，不代表143829现在仍未验。**

### 已有实拍事实，不能改写为两步通过

已实读 `/workspace/verify-shots/blue-input-142335/canonical-launch.log`、`thinking-before-crash.webp`、`pasted-exact-before-enter.webp`：
- canonical client1024×576、scale1.5，status_in_client=true。
- 文件正文Ctrl+A/C→工具条粘贴，clipboard-dispatch / interactive-enter-route / ai-request-accepted均为 **11字、33bytes、exact_standalone=true**，公开hex完全相同；tab-1 / RequestId(1)，proposal-ui kind=FIRST。此次精确输入到FIRST路由已由GUI日志证明。旧140519输入不符不能据此认作matcher回归。
- 紧接FIRST组件构造在 `gpui-pre-0.3.12/src/elements/div.rs:867` panic：`hover style already set`。**FIRST未批准，SECOND未到，external未测；蓝/绿/按钮外观没有渲染后实拍，不能标过。**

### 确定根因及修复边界

`terminal_controls::action_button`既通过`ButtonCustomVariant.hover/active(color)`提供状态颜色，又在Button实例上调用`InteractiveElement::hover(style closure)`。前者只是颜色setter；后者提前占用了base的单个hover槽位。组件自身 `button.rs:751`无条件注册一次hover（disabled也注册），于是二次注册触发div断言。不是窗口尺寸/模型/输入引起的崩溃。

**只删除实例的hover closure**，所有状态颜色仍由CustomVariant传入、让组件内部唯一hover/active注册消费。保留Theme::update正确tokens、真实GPUI按钮、蓝#007aff、蓝hover/active、24px真实hit高度、3px圆角、12px文字、审批绿边#70ad82；未退黑或禁用交互。审计同意/取消/发送均共用此helper，无额外实例focus/active/disabled-style注册；app剩余hover是普通Div树行，`.focus`是FocusHandle操作，不是重复style。

为测试生产路径，将原有Pending/static卡片样式原样提取为`pending_card`/`static_card`，NativeApp真实渲染直接调用，不另画“测试专用假卡”。路由、输入审计、matcher、主题、PTY及其余native/services源码摘要与142335完全一致；变动仅app委托/shared-controls、dev-dependency与测试lockfile。

### 真正GPUI layout/prepaint/paint回归，而非纯model测试

`terminal_controls::render_tests::real_card_states_draw_and_keep_actions_interactive`使用同版本`gpui-pre/test-support`的TestAppContext/TestPlatform，真实`Window::draw`调用组件构造、layout、prepaint、paint；**不打开桌面窗口、不Shell驱动GUI，也不生成截图**。test-support只在dev-dependency；生产build不带此feature。

- `terminal-hover-before-draw.log`：保留旧重复hover时，相同真实draw测试精确复现div.rs:867、`hover style already set`（exit101）。这不是仅从源码推断。
- `terminal-hover-native-tests.log`：修复后实际绘制 **Pending / Executed / Cancelled / Disabled**。Pending实际同意/取消/发送均测得24px hit bounds；Executed/Cancelled没有残留同意/取消。真实hover、按下、释放逐次draw，focus以及raw Enter/Space激活；enabled pointer/keyboard各恰一次、disabled零次且不获取focus。Disabled的24px测量覆盖全部三按钮。
- 组件harness只计数事件，不执行命令，不能冒充实际PTY审批；完整NativeApp桌面、字体像素、蓝绿最终观感、剪贴板及两模式链仍必须由父实拍。
- 本轮native30、services83串行通过，`terminal-hover-build.log`构建成功（已有warning未掩盖）。精确binary隔离selftest EXIT0（`/tmp/omnipanel-native-hover-fix-selftest-143829`），`terminal-hover-self-test.log`含两模式11字exact=true、FIRST真实exit0/输出、SECOND单独审批/取消；该自动链不代替GUI剪贴板与逐按钮验证。这些均不算GUI通过。

可独立复跑无桌面崩溃回归（不是launcher）：
```bash
cd /workspace/omnipanel-native-mvp
CARGO_TARGET_DIR=target-rs199 CARGO_INCREMENTAL=0 RUSTFLAGS='-C debuginfo=0' \
cargo +stable test -p omnipanel-native -j1 \
  real_card_states_draw_and_keep_actions_interactive -- --nocapture
```

### 本轮独立产物 / 父立即启动

- binary `/workspace/omnipanel-native-mvp/dist/omnipanel-native-hover-fix-143829`
- SHA256 `563ec9ff317f300fec5a7c3b09c6f30264f4d637bd95055369233eeff4153507`
- mtime **2026-11-12 14:38:29.276053870 +0800 (Asia/Shanghai)**；197777120 bytes，独立inode 556600、nlink1。
- `terminal-hover-artifact.json`保存新binary及源码摘要；142335/140519/round15旧binary hash、mtime逐个校验完全未改。

```bash
OMNIPANEL_NATIVE_BIN=/workspace/omnipanel-native-mvp/dist/omnipanel-native-hover-fix-143829 \
OMNIPANEL_NATIVE_HOME=/tmp/omnipanel-native-hover-fix-gui-143829 \
OMNIPANEL_NATIVE_AI_MOCK=1 OMNIPANEL_NATIVE_FIXTURE_INPUT_TRACE=1 \
GPUI_X11_SCALE_FACTOR=1.5 OMNIPANEL_NATIVE_CLIENT=1024x576 \
/workspace/omnipanel-native-mvp/scripts/run-omnipanel-native.sh
```

### 仅本次缺陷的精确双模式桌面步骤（父computerUse执行）

1. 用上述canonical1024×576@1.5启动，保存launch.log；确认底部命令栏/状态完整。此前142335的status_in_client=true不是本binary的新截图。
2. 以文本编辑器打开 `/workspace/omnipanel-native-mvp/scripts/gui-round14-prompt.txt`，点击**文件正文**Ctrl+A/C（不要复制文件路径/聊天句子）。正文只有`请连续执行两条夹具命令`，11字33bytes无换行。
3. 新会话保持**直通**，工具条粘贴，不应提交；按Enter。核同tab的clipboard-dispatch→interactive-enter-route→ai-request-accepted均exact=true，proposal FIRST。**这次必须等完整待确认卡真正绘制且不崩溃**；实拍蓝色矩形同意按钮、24逻辑px高度感/命中、清楚绿边，hover/按下不崩溃。
4. 点同意一次→实际history出现`MOCK-ROUND8-FIRST`及真实result/exit→`echo MOCK-ROUND8-SECOND`独立待确认。取消SECOND，显示已取消/未写终端，不能出现SECOND的PTY执行输出或残留pending动作。保存这一张代表图和取消图；不要把提案里的SECOND文本算执行。
5. **新建另一个真实native会话**，明确切到**命令栏**，再次从同一文件正文复制/粘贴，核栏中完整11字；用Enter提交一次，成功接受后清空。重复FIRST批准→真实结果→SECOND取消。确认发送按钮实际蓝色、hover/按下不崩溃；log为另一个TabId/独立初始RequestId，非上一个模式的重投。可额外核一次空输入无重复提交，但不泛化重测所有功能。
6. 任一步崩溃、exact=false、无真实FIRST或跳过SECOND审批即失败并保留log；未拍到的状态不标过。**本轮未自己进行这些GUI步骤。**

原q中文粘贴后不退/IME/真实模型/跨块混合AI选择与拖选/reflow桌面覆盖/并发HTTP偶发仍保留，不因本次修复归零。140519已证明120行真正滚动时底栏固定，不重复将空内容滚轮当新通过。没有纳入误发DiskTree要求，未触prod/Windows/云/发布。

## 140519 实拍失败归档与同缺陷根因修复（2026-11-12，Asia/Shanghai）

**140519 GUI未通过，设计没有完成。新修复 binary 也没有实拍，不能标视觉通过。** 已实读：
- `/workspace/verify-shots/terminal-design-140519/ai-proposal-local-mock.webp`
- `/workspace/verify-shots/terminal-design-140519/long-history-scrolled-up-canonical.webp`
- 同目录 `canonical-launch.log` / `default-launch.log`。

真实通过仅限：canonical client1024×576@1.5；120行HISTORY实际滚动，max_y1765/overflow=true；非底端input/send/status同屏完整；default client1264×728、status_in_client=true。等宽、自然宽代码、紧凑tree/chrome及思考浅蓝可见改善。失败项为主按钮/发送仍黑、按钮太小像pill、待确认绿边太淡。crossblock/tab/reflow/q此次没有操作，不能标绿。

### 黑色/小按钮的确定根因，不是再次假定 token 有效

1. gpui-component0.9.1 `button/button.rs:1021` 的 Primary背景读取 **`theme.tokens.button_primary`**，不是我们修改的`theme.colors.button_primary`。`theme/mod.rs:481` 的`sync_base`明确不改tokens。之前直接修改legacy colors再sync_base，只让两套存储漂移；所以手写淡蓝Div生效、组件主按钮仍默认黑。新增native回归直接复现“改colors而paint token不变”。
2. 启动顺序改为 `Theme::change(Light)` 后 `Theme::update(...)`，由官方reconcile同步colors/tokens/Base，不让模式初始化覆盖后续编辑。启动日志 `[terminal-theme] authoritative_paint_matches_blue=true legacy_matches_blue=true`应同时出现。
3. 同时对同意/发送/取消使用**真正GPUI Button**的sanctioned CustomVariant +显式实例样式：主色#007aff、hover/active蓝、白字；实际按钮layout `h/min_h=24px`、圆角3px、px8。不是画一块蓝背景冒充按钮。主按钮文字走12px base，不再用XSmall的9px。
4. 原来的`xsmall().h_5()`是1.25rem；组件Root把rem设为12px（`root.rs:714`），所以实际只有**15px**，不是声称的20px；XSmall内部`button_text_size`再次设9px，覆盖外层text_size。现在高度用px独立于rem，真实hit-area也是24px。`terminal-action-layout`只报告content probe与请求hit高度，不能把内部探针当截图像素证明。
5. 审批边框直接显式#70ad82，较原#9dcea8加深；不是继续依赖全局主题继承。

### 旧输入证据的边界与本次定位链

旧截图toolbar是**命令栏**，输入框保留句子；不是直通测试。异常字形同时见于原生Input、AI语义行、代码chip，三者不走VT cell renderer，不能仅拿“VT中文宽度错位”解释全部。旧日志没有任何`fixture-input`/`fixture-paste`的chars或exact=true记录：旧诊断还要求contains“夹具命令”才输出，末字一旦不是“令”就完全不记。**不能倒推原clipboard具体字节，不能将其称精确11字已经通过，也不能断言GUI复制或classifier某方已确定有错。** 单步echo只证明走了fallback，不能直接宣布完整多步回归。

本轮没有放宽matcher；`ai/propose.rs` SHA256仍 `9dda335f72864fc6e4e57165bf46506c8f0f795f940562c6cbc65e68dde688bb`，与140519源码摘要完全一致。新增负例“请连续执行两条夹具命请”必须仍走普通echo，不得当FIRST。确切输入应为11字/33 UTF-8 bytes，末字“令”U+4EE4，不是“请”U+8BF7；仅chars11不能证明内容相同。

可选 `OMNIPANEL_NATIVE_FIXTURE_INPUT_TRACE=1` 后记录 clipboard-dispatch、command-before/after-insert、编辑器自身Change/clipboard快照、interactive-enter-route、command-submit、ai-request-accepted 与 proposal-ui。每条含stage/tab/mode/request/chars/bytes/exact；只有字符属于公开夹具句子字符集的短文本才记录hex/codepoints，任意输入内容均省略。默认不开启，也不无端读取剪贴板。若剪贴板阶段已错、插入后才变、提交后才变、或exact=true却OTHER提案，可分别定位；不再用截图猜字节。

另外旧命令栏提交后确实不清空，这本身**不证明当时重复投递**。现在只有请求成功接受才清空Input；空值不会二次提交，已有pending/streaming/executing拒绝再开request。Send后归还命令栏焦点；无秘密日志能核同一个请求是否重复接受。

### 同一公开文件第一行的两个独立模式实际后端检查

`terminal-blue-input-live-modes.log`：同一 `scripts/gui-round14-prompt.txt` 第一行，interactive→真实Readline bracketed paste/可信Enter；external→同一行的命令栏paste语义/明确提交，批准前零PTY写。每种模式独立loopback SSH/PTY、独立session/request；IR FIRST批准后实际capture exit0且含FIRST，SECOND独立待确认然后取消，写次数仍1。IR与HTTP各路径均实际执行验证。日志示例request1/2属于interactive，3/4属于external，session带mode前缀。**这不是本binary的GUI剪贴板/InputState实拍通过**；编辑器插入阶段由新trace在父GUI中核实。

### 新独立产物（修复待实拍）

- `/workspace/omnipanel-native-mvp/dist/omnipanel-native-blue-input-142335`
- SHA256 `6f978a3000d7fc39be95f88e3c1cb48924fdf277a0d0874fad3aba25d7132ed9`
- mtime **2026-11-12 14:23:35.850516420 +0800（Asia/Shanghai）**；197779024字节、nlink1。
- 构建沿用rustc1.99.1、target-rs199、-j1、CARGO_INCREMENTAL=0、RUSTFLAGS=-C debuginfo=0。
- `terminal-blue-input-native-tests.log`29通过，含双主题存储根因/公开字节负例；services83串行通过；exact binary独立HOME self-test EXIT0（`terminal-blue-input-self-test.log`）。这些不是视觉完成证据。
- 140519原binary/hash/mtime保持不变，round15也不覆盖；没有打包/发布/新Page/正式环境/Windows/DiskTree操作。

```bash
OMNIPANEL_NATIVE_BIN=/workspace/omnipanel-native-mvp/dist/omnipanel-native-blue-input-142335 \
OMNIPANEL_NATIVE_HOME=/tmp/omnipanel-native-blue-input-gui-142335 \
OMNIPANEL_NATIVE_AI_MOCK=1 OMNIPANEL_NATIVE_FIXTURE_INPUT_TRACE=1 \
GPUI_X11_SCALE_FACTOR=1.5 OMNIPANEL_NATIVE_CLIENT=1024x576 \
/workspace/omnipanel-native-mvp/scripts/run-omnipanel-native.sh
```

### 父进程最小GUI复核：只针对同一缺陷，不泛化重测

1. **稳定复制**：浏览器打开 `file:///workspace/omnipanel-native-mvp/scripts/gui-round14-prompt.txt`。这是已核实仅一行、33 bytes、无末尾换行的纯文本文件。点击文件正文使焦点离开地址栏，Ctrl+A再Ctrl+C（全文件恰是第一行11字），不要从聊天网页/富文本拖选；不装编辑器/IME。每次粘贴先看trace，不凭截图说exact。
2. tab1明确切**直通**。真实空闲prompt Ctrl+U清行后，通过工具栏粘贴同一clipboard。核 `clipboard-dispatch exact_standalone=true chars=11 bytes=33`；若不真，停在粘贴阶段重复制，不能继续冒认。Enter后`interactive-enter-route`和`ai-request-accepted`仍exact=true且mode=Interactive；FIRST蓝色24px矩形→批准→真实FIRST/exit0→SECOND独立待确认→取消。截图核绿色边框和实际按钮命中区域，不用日志代替颜色实拍。
3. tab2新建并连接，明确切**命令栏**；输入框Ctrl+A/Backspace清空后，通过同一工具栏粘贴。`command-after-insert`应exact=true。明确Enter一次：`command-submit`/`ai-request-accepted`仍exact=true、mode=External、新request/tab；输入框被消耗清空、Send蓝色24px。完成FIRST批准→真实结果→SECOND取消。重复按一次空输入Enter不应新增accepted request。截图核两种主按钮不是黑色或tiny pill。
4. 预期hex：`e8afb7e8bf9ee7bbade689a7e8a18ce4b8a4e69da1e5a4b9e585b7e591bde4bba4`。若哪个stage首次不同，就报告该stage的已知公开hex/codepoint差异；不是靠matcher通配补救。

本次无需重测已有120行长历史/全数据库/IME/云/q；长历史140519实拍通过证据保留，新按钮/输入修复仍须此binary实拍。已知q/真实模型/IME/混合AI正文选择等缺口照旧。

## 对照与明确差距

本轮读取了实际文件：
- `/workspace/omnipanel-native-design-refs/approved-terminal-design.jpg`，1024×576。
- `/workspace/omnipanel-native-design-refs/user-terminal-actual.png`，1028×602。
- `/workspace/verify-shots/round15/first-result-second-proposal-pending.webp`。
- `/workspace/verify-shots/round15/external-commandbar-footer-after-scroll.webp`。

第十五轮已证明底栏与两步审批链，但对照仍有：带文字的宽活动栏、扁平会话列表、终端字体实际近似比例字体、黑色主按钮、白/灰思考条、全宽灰代码大块、调试式蓝色结果、重复状态信息。不能把那两张图称设计完成；第十三轮大黑 VT 的视觉失败结论仍然保留。

**Canonical 为 GPUI client 1024×576、应用 scale1.5。** 比较时裁去 Linux WM 标题栏/桌面任务栏，对齐 client，不把 1280×800 整屏机械等比放大参考字号。应用内逻辑尺寸固定：活动栏40、树248、tabs30、toolbar28、status22；内容左边288，卡片外宽570/内宽546。参考左边约290、卡片约540，以用户认可设计为主要尺寸基准。另单独在1280×800桌面@1.5检验适配；默认启动仍结合真实 display/client 留出 WM 余量，绝不改系统缩放。

## 实现映射（源码实现不等于本 binary 已实拍）

| 设计元素/体验 | 本轮实际实现与来源 | 尚需证据/边界 |
| --- | --- | --- |
| 活动栏/树/tabs | 40px icon-only；248px树；真实 SSH 测试会话分组可折叠，实际 native tabs 计数；23px单行截断、悬停/浅蓝选中、真实连接状态点；tabs有实际状态点，标题宽受限 | 仅终端/原有数据库入口；不伪造其他模块、Windows host 或远端连接。原生 WM 外框仍不同于参考的集成标题栏 |
| 树键盘 | 焦点在树时 左/右折叠展开，上/下/Home/End在真实tab间选择，Enter/Escape归还输入焦点；普通按键不会被树转成假终端内容 | GUI键盘与hover待本binary复核；没有 DiskTree 路径交互 |
| 紧凑 chrome | toolbar28/status22，模式开关真实；20px按钮并显式12px文字（`compact()`本身只改padding，不能替代实际height）；主按钮使用蓝色组件tokens | 若截图仍黑色或裁切就是失败，不接受源码声称对齐 |
| 思考/审批/代码 | 淡蓝底与细蓝边、蓝标签；绿色审批边框；代码为有界自然宽度等宽chip，不是整行灰板；紧凑6px卡间距；已取消/执行中/实际退出码状态，无历史重复pending动作 | 使用本地模拟模型，思考文本不是云模型证据；危险命令仍原双确认 |
| 真实结果 | `PtyExecBridge.completed(session,request)`→`ExecutionResult`→蓝色退出码/实际输出短预览；不再解析AI自然语言推断成功，不用“已读取真实输出”当总结；调试协议文本折叠 | 这是确定性执行结果，不伪造语义总结、cargo测试成功或真实模型 |
| 字体/光标/ANSI | 使用本机已安装的具体 `DejaVu Sans Mono`，12px/17px行高/7.225px cell；不再依赖GPUI不保证解析的CSS `monospace`；CJK每个宽字符独占两格盒，保留真实组合字符；白VT默认色/ANSI16/256/真彩色保持 | 中文回退字体最终观感/IME尚未验；ANSI粗体/斜体等未完整映射，不称完整VT字体兼容 |
| 文档与VT | 每tab TerminalDocument 冻结真实cells、AI/Followup按时序插入，只有当前suffix可编辑；外层viewport独立测PTY几何；busy/alt/primary TUI仍独占stage，不混入document scroll；busy resize不归档TUI帧 | 非虚拟化文档，极大历史性能未验；无截图/装饰prompt/手写cargo输出冒充终端 |
| 历史reflow | snapshot保存Alacritty WRAPLINE；冻结源不修改，按当前列数重排软换行，保留硬换行、ANSI、CJK/组合字符；反复变窄/变宽从原源重排，resize不重写shell历史 | 复杂TUI转回primary、跨保留边界等情形未穷尽；需真实窄窗截图 |
| 选择/复制 | 按真实paint bounds hit-test，per-tab跨多个PTY历史block与live suffix拖选/正反向复制；保留软换行与中文；Ctrl+Shift+C无选区也绝不降级为SIGINT；Ctrl+C照旧交PTY | 不包含AI卡正文的混合富文本选择；拖到视窗外自动滚动未实现；新的跨block GUI路径待验 |
| 输入与焦点 | 卡动作归还正确焦点；busy/TUI不论模式都原样写PTY，不积累假typed_line，也绝不AI分类；Ctrl+U/CSI/历史键交Readline，避免把控制字节串入自然语言 | 原可信中文Enter保留为预期触发AI；高级中间位置编辑/多行prompt未完整验收 |
| 状态真实 | cwd仅来自**该会话**OSC7（夹具bash报告真实 `$PWD`），缺失则路径未知；显示只读禁用，tooltip说明路径浏览未实现；bash/Linux/cols×rows来自实际夹具与几何，exit来自OSC133 | 不是本机路径冒充远端；无假模型列表/隐私/监控数据；没有生产/远程shell兼容承诺 |
| 长历史/底栏 | root使用实际client，footer/root absolute bottom；commandbar在pane bottom；只有内部document滚动；新增 `[terminal-document-scroll]` offset/max/overflow 日志 | round15内容未超viewport。**本binary长历史+固定底栏尚待GUI实拍，不标通过** |

## q 的真实诊断与仍未解决项

旧 live test 仅断言 Enter 分类，没有实际写CR，q失败后Ctrl+C恢复仍把整项标绿。本轮实际写CR，并把 clean top 裸q、粘贴中文+Enter后的q、追加Enter与Ctrl+C分别记录。现有本地真实SSH/PTY诊断：clean top裸q返回Idle；中文粘贴+Enter后裸q仍Busy，追加Enter也未恢复，Ctrl+C可恢复。复现不依赖 GPUI/AI 分类，但**尚未定位该后端输入状态的最终根因，不能说q已修复**。同时修复了另一个确定的UI路径：External模式终端焦点下除Ctrl+C外吞键，busy归焦仍去命令栏；现在前台TUI拥有原样键流，保留可信prompt/忙碌保护门闩。只记录 q/Enter/Ctrl+C 的公开键名、TabId、mode/state，不记任意输入或秘密。

`--self-test`成功标签改为 `terminal-top-paste-ctrl-c-recovery-ok`，不再以合并 q 标签制造通过。并发HTTP捕获空事件偶发仍未解决，串行通过不等于并发可靠。真实模型/IME/生产SSH均未测试且未触碰。

## 140519历史实现产物与自动检查（GUI结论以上节为准）

- 独立 binary：`/workspace/omnipanel-native-mvp/dist/omnipanel-native-terminal-design-140519`
- SHA256 `871c3c87ce052f4f29fbbff54c90af2491527502ccf98c3e87537e4b9268005f`
- mtime **2026-11-12 14:05:19.468594296 +0800（Asia/Shanghai）**；197691232字节、inode 556506、nlink 1。
- rustc/cargo stable1.99.1；`CARGO_TARGET_DIR=target-rs199 CARGO_INCREMENTAL=0 RUSTFLAGS='-C debuginfo=0'`，`-j1`。
- `terminal-convergence-native-tests.log`：27个native自动测试通过，含软/硬换行、ANSI、CJK组合字符、跨PTY块复制与scaled viewport模型。
- `terminal-convergence-services-tests.log`：83个服务自动测试串行通过。`terminal-convergence-build.log`编译成功。旧编译warning仍存在，未称无warning。
- **上述独立binary** `--self-test` EXIT0，独立HOME `/tmp/omnipanel-native-design-selftest-140519`；`terminal-convergence-self-test.log`含11字 exact=true、IR/HTTP各自第一/第二提案、真实PTY审批/取消链；也明确记录 clean-q=true / pasted-q=false。不把测试数字或EXIT0当视觉/q全部通过。
- `terminal-design-artifact.json`保存binary与源码摘要。旧round15 SHA256仍 `03980998499a1709c81b733baea4caca893cd289d6b451da368148a8d6a8d067`，mtime ns仍 `1794459919142251902`；未覆盖/打包旧文件。

默认1280×800桌面适配启动（父真实桌面操作）：
```bash
OMNIPANEL_NATIVE_BIN=/workspace/omnipanel-native-mvp/dist/omnipanel-native-terminal-design-140519 \
OMNIPANEL_NATIVE_HOME=/tmp/omnipanel-native-design-gui-140519 \
OMNIPANEL_NATIVE_AI_MOCK=1 GPUI_X11_SCALE_FACTOR=1.5 \
/workspace/omnipanel-native-mvp/scripts/run-omnipanel-native.sh
```
Canonical 对照启动（独立新HOME）：
```bash
OMNIPANEL_NATIVE_CLIENT=1024x576 \
OMNIPANEL_NATIVE_BIN=/workspace/omnipanel-native-mvp/dist/omnipanel-native-terminal-design-140519 \
OMNIPANEL_NATIVE_HOME=/tmp/omnipanel-native-design-gui-140519-canonical \
OMNIPANEL_NATIVE_AI_MOCK=1 GPUI_X11_SCALE_FACTOR=1.5 \
/workspace/omnipanel-native-mvp/scripts/run-omnipanel-native.sh
```

旧 `round15-130519` 原文件/hash/mtime不改。自动验证不是视觉验收；本轮没有自行打开GUI或做假图。

## 140519原计划GUI脚本（历史；本次只按上节最小复核）

启动：见本文最终产物命令。Canonical加 `OMNIPANEL_NATIVE_CLIENT=1024x576`；默认适配检查不设该变量。使用新fixture HOME，不读取正式配置/钥匙串。截图目录由父自行选择；不能拿round15图冒充本次。

1. **Canonical造型**：连接自动提供的本进程SSH夹具。真实prompt出现后，对比参考的40px活动栏、真实分组/选中/计数、30/28px tabs/toolbar、白底等宽行、紧凑字体/边框。折叠/展开一次，hover与键盘一次；不要求伪造参考中的多主机。截包含整个client的图。
2. **同一两步链**：直通，精确粘贴 `请连续执行两条夹具命令`（11字，现存 `scripts/gui-round14-prompt.txt`），确认粘贴未自动提交；Enter应触发本地模拟AI。第一条必须是 `echo MOCK-ROUND8-FIRST`，主按钮必须蓝色、思考条淡蓝、代码不是全宽灰板。批准FIRST → history真实出现FIRST → 蓝色实际退出码/输出块 → SECOND独立待确认，同屏截图；取消SECOND必须无实际SECOND执行，状态不再许诺执行。
3. **真正长历史 + 固定底栏**：在已空闲直通prompt执行下述真实只读shell命令（不是AI预填输出）：
   `for i in $(seq 1 120); do printf 'HISTORY-%03d\n' "$i"; done`
   等真实prompt回来，切命令栏。必须有 `[terminal-document-scroll] max_y>0 overflow=true`，滚上去到HISTORY-001，再滚回120；在**非底端**同屏拍完整输入/发送/status，确认底栏没有随内容滚。默认1280×800桌面、scale1.5另拍一次，核 `[shell-layout] status_in_client=true`。只有日志不算视觉通过。
4. **一个选择/隔离检查**：在两个真实PTY历史段间拖选（跨卡可跳过AI正文），Ctrl+Shift+C复制到命令栏，肉眼核对原文字与中文，不按Enter、不执行；清空。真实“+”新建第二tab，连接，确认计数2，切回原tab保留各自内容/模式/滚动。Canonical/更窄窗口往返一次，观察长行软折行不吞字、硬换行不乱并，现有批准/取消无复写。
5. **q只做定向记录，不冒称通过**：前台top仍必须满stage；clean top的q与中文粘贴+Enter后的q分开记录，核 `[foreground-key]` 是否到达；若未退，用Ctrl+C恢复，再真实echo。不要绕过busy门闩，不改变为自动运行中文或自动连按q。无需重测所有数据库/云/IME。

任何字体、间距、蓝色或长历史布局不符合实拍，仍是待修，不把本文件的实现表称“100%设计完成”。
