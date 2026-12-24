# Real sessions first batch — 2026-11-13 (Asia/Shanghai)

**Not complete terminal parity.** Full source-backed mapping: [TERMINAL-FEATURE-PARITY.md](TERMINAL-FEATURE-PARITY.md). This batch delivers a normal real local PTY and generic pinned SSH; no production deployment, cloud, real-server or IME acceptance.

## 当前 20261122-150642：设置 Cancel/Escape 不写盘、不应用（Asia/Shanghai；新 GUI 待父，不继承 143828 Cancel 为 PASS）

`dist/omnipanel-native-settings-cancel-20261122-150642`；SHA256 `ddce911fbd9c7ea3041ed1e403484cf87f69a230728a1f0c5a7eaaf917ee5227`；mtime **2026-11-22 15:06:42.142347722 +08:00 (Asia/Shanghai)**；203195664 bytes。manifest `native-settings-cancel-artifact-20261122-150642.json`。执行者**未自启 GUI**、未上用户 Windows、未改 143828。八项隔离 exact CLI 全 EXIT 0。

### 父专用：至多三项独立 GUI 脚本（隔离启动，勿接生产 HOME）

脚本目录：`dist/native-v0870-work-20261122-cancel/gui-scripts/`。共用隔离根默认 `/tmp/omnipanel-native-gui-150642`（可用 `OMNIPANEL_GUI_HOME` 覆盖）。未设置 test/mock/fixture/补全 root。不要用生产 `~/.omnipd` 或本机 keyring。不要用 143828 的旧隔离根来验收本产物。

1. `01-launch-isolated.sh` — 全新隔离 HOME 正常启动，打开「更多操作 → 终端设置」。
2. `02-restart-same-home.sh` — 用**同一**隔离根重启（应在明确保存之后）。
3. `03-cancel-checklist.sh` — 打印本产物必验清单后启动：**主项**是先可选明确保存一组值，再改草稿为块/关/1000，点「取消」中心（不要点「保存并应用」），确认 JSON 未创建或内容与 mtime 仍是取消前已保存值，活光标未变成草稿，重开面板是已保存值；Escape 同样；然后明确保存仍生效。不要把 143828 Cancel FAIL 或本轮自动测试当成桌面 PASS。状态栏历史间隔号仍只记录。

## 历史 20261122-143828：光标样式/闪烁/回滚行数 + russh nodelay（Asia/Shanghai；独立 GUI mixed，Cancel FAIL）

`dist/omnipanel-native-cursor-scrollback-20261122-143828`；SHA256 `bbc18128bf3381fbeda02b342417e007fa2cfa360867fa923ae715424dac12ff`；mtime **2026-11-22 14:38:28.779109227 +08:00 (Asia/Shanghai)**；203185864 bytes。manifest `native-cursor-scrollback-artifact-20261122-143828.json`。官方只读基线 v0.8.70 / `47655232c315c7fa18d63890e6f21bd725b651d6`。八项隔离 exact CLI 全 EXIT 0；执行者**未自启 GUI**、未上用户 Windows。旧 `dist/` 大二进制与 `native-provider-work-20261113/` 本轮 remount 后当前缺失；根上 artifact json 与 `/workspace/verify-shots` 未删除、未改写。

父独立 GUI 证据 `/workspace/verify-shots/cursor-scrollback-143828/results.txt`：光标样式会真实变化（默认竖线）、闪烁开/关可见、回滚芯片默认 10000、明确保存与同隔离根重启恢复、普通 printf 与标题「本地终端」通过；**Cancel 明确 FAIL**（文案「保存才应用，取消不改」，但取消把草稿写入 JSON 并应用到活光标，关键截图 after-cancel-block-cursor.png、settings-after-cancel-reopen.webp、terminal-settings-after-cancel.json）。非法 2000 因只有芯片未桌面验证；闪烁周期目测约 1.9s，「保存后计时重启」未独立计时。状态栏间隔号仅记录。以上结论只归 143828，**不得继承到后续产物，尤其不得把 Cancel 写成已通过**。本轮未改该 binary/hash/mtime/manifest。

### 父专用：至多三项独立 GUI 脚本（隔离启动，勿接生产 HOME）

脚本目录：`dist/native-v0870-work-20261122/gui-scripts/`。共用隔离根默认 `/tmp/omnipanel-native-gui-143828`（可用 `OMNIPANEL_GUI_HOME` 覆盖）。未设置任何 `OMNIPANEL_NATIVE_TEST_MODE` / mock / fixture / 补全 root。不要用生产 `~/.omnipd` 或本机 keyring。

1. `01-launch-isolated.sh` — 全新隔离 HOME 正常启动，确认浅色终端/CSD/蓝 24px/紧凑结果仍在，打开「更多操作 → 终端设置」。
2. `02-restart-same-home.sh` — 用**同一**隔离根重启，确认光标样式/闪烁/回滚行数与字体设置写盘后仍在。
3. `03-settings-checklist.sh` — 打印本产物待验清单后同样启动：块/竖线/下划线绘制、闪烁开/关约 1s 周期、回滚 1000/5000/10000/50000 保存与取消不写、取消/重置；不要把设置页当全 settings 验收。主壳状态栏历史间隔号残留不是本轮重做范围。

## 历史 20261113-122450：真实OpenAI-compatible配置 / 流式请求 / 逐tool批准（Asia/Shanghai；新GUI待父）

`dist/omnipanel-native-provider-20261113-122450`；SHA256 `71672a2b92061a8ef82158974925c964f07ec7d6343fb7c5486d4abb15495e09`；mtime **2026-11-13 12:22:01.357231759 +08:00 (Asia/Shanghai)**；203079928 bytes。manifest `native-provider-artifact-20261113-122450.json`。

正常入口：终端「更多操作→AI Provider配置 · 保存不联网」。当前只有真实接线的 `openai-compatible`，明确输入完整endpoint base URL、手动model、1–120秒请求超时、masked key；没有一排假provider/模型列表。已配置model显示在有界135px toolbar chip，保留24px蓝色/compact/CSD/minimum，原普通Shell/NL/#/agent/拒绝Plan与busy/TUI/unknown/审批保护仍在。保存/选择模型**不发请求、不探测外网**；只有明确提交的AI请求才调用真实client，无mock fallback。

非secret配置存独立native根 `ai-provider.json`；**key仅进程内存，重启必须重填**，不存JSON/SQLite/history/log，不读取生产配置/正式key/keyring，取消销毁masked字段草稿，重开为空；masked字段不能复制明文。key草稿清除→取消不清当前key，清除后保存才清内存。endpoint改变且未填新key会清掉旧key，防止把旧凭据带到新目标。未配置/空key仍可见未发送；URL禁止userinfo/query/fragment，HTTP只允许loopback IP、远端须HTTPS；无redirect/自动proxy/自动模型发现。配置改变停止未完成AI请求/未批准工具，不自动kill已经批准运行的PTY命令；不是安全钥匙串或RAM清零保证。

实际正常链路：`NativeApp::start_ai` → `ProviderConfig::backend` → **已提取官方OpenAiProvider**的真实headers/messages/model/tools/HTTP SSE → 已提取 `InternalOrchestrator::run_turn` → 原 `ApprovingToolExecutor/ApprovalSlot` → 真实terminal卡片逐tool按钮批准 → 当前会话真实PTY及OSC133有界输出捕获 → 原编排的后续tool_result请求。未批准不写PTY；第二步取消/关闭不会执行第二命令。思考/文本/错误进入实际timeline，tool参数须完整JSON command，不用fixture提示词推导冒充模型工具；含当前凭据的提案拒绝写PTY/history。取消停止消费并作废晚到回复，tab/request/PTY generation守卫保留。原同步IR callback的128事件队列过载明确fail closed，不静默丢字后继续执行；GPUI线程按16ms轮询生产接收队列，避免Tokio线程直接唤醒前台waker。

### 自动证据（不是桌面智力/外部模型验收）

- 正常GPUI真实菜单→provider/endpoint/model/timeout/masked key字段→取消/非法/保存/清除；复制不泄露key、键盘/保存没有PTY input write，保存时本轮HTTP记录为零。重启恢复非secret但没有key；生成的本轮native配置/history/SQLite及新日志不含合成token。
- 本轮自起127.0.0.1随机高端口**合成HTTP/SSE协议服务，不是AI模型**；正常真实client发送Authorization Bearer、`/v1/chat/completions`、model/stream/messages及 `omni_terminal_exec` schema。SSE按7字节分片（跨UTF8中文/emoji）解析真实思考与两段文字，tool JSON也分片；不是旧内部mock provider。修复提取client逐TCP chunk lossy UTF8的问题；原400 thinking-options兼容重试保留但响应正文不再写log。
- 实际GPUI批准首个printf后真实LocalPTY输出PROVIDER-FIRST，后续HTTP请求携真实OSC捕获tool_result；第二提案出现但无PTY write，实际取消后共一次输入写、两次HTTP请求，没有第二命令输出/历史写入。401/断流/超时均真实HTTP路径、错误脱敏，无mock fallback；实际双tab迟到回复不串draft，实际disconnect/generation与close-unapproved路径不执行。
- 严格串行 **core17 / services110 / native54 + build** 全过；最终独立binary **provider/settings/completion/commandbar/search/history/sessions/legacy 八项exact EXIT0**。provider exact只验证配置和真实协议/client，PTY+逐tool按钮的证明来自实际NativeApp GPUI，不把单HTTP测试冒充完整ShellAgent。legacy top paste+Enter→q仍false，不能外推全应用能力。

日志 `dist/native-provider-work-20261113/final3-{core,services,native,build}.log`、`exact2-*.log`；flags保持 `CARGO_TARGET_DIR=target-rs199 CARGO_INCREMENTAL=0 RUSTFLAGS='-C debuginfo=0' cargo +stable … --offline -j1`，测试 `-- --test-threads=1`。早期候选121451保留但**已弃用、不得启动验收**：它的exact日志暴露timeout URL随机端口数字被误归HTTP403；最终版改为精确HTTP状态前缀判断，增加40123/40323端口回归与逐错误类别断言，重跑完整套件/新exact。所有旧开发/失败日志保留，不用旧候选exit0掩盖语义缺陷。

**边界/剩余缺口：** 仅单OpenAI-compatible配置与串行 `omni_terminal_exec` 真实纵切；没有迁完官方多provider/model registry、Anthropic/Ollama/ACP/agent-source、自动模型目录/appendV1/代理策略、secure store或完整frontend ShellAgent/observing/autocontinue/agent-session/Plan。并行交错多tool delta、长流/高并发压力未验，不保证所有兼容厂商逐角一致。PTY捕获仍是OSC133完成的有界真实输出，未完成/取消/超时不伪造成功。cursor/blink/scrollback等设置与远端SFTP补全等旧缺口仍在。**本轮外部模型/provider API调用为0，真实AI智力与生产连接完全未验**；无真实凭据/host22/Windows/系统IME/官方debug服务/发布。不是100%，新binary独立桌面GUI待父。

### 独立旧GUI归属（不继承给当前provider binary）

- **114633 settings桌面partial/core通过**：已读 `/workspace/verify-shots/settings-114633/acceptance-summary.log`。合法字体/字号/行高/root保存及同HOME重启恢复；stty实际观测**13 62**，日志62cols；字号999/不存在root拒绝、修改取消不生效；无env scope空禁用→正常UI启用真实中文空格路径草稿；public-b重启仅only-b、public-a越界无候选；CtrlR历史8条不执行/CtrlF匹配、正常stdout及AI未配置、reset仅草稿取消且history保留通过。**精确选区命中、settings字段不泄漏PTY、scope in-flight旧异步结果拒绝三项独立GUI仍UNVERIFIED**；SSH本轮未测，before/after frames未打包，不能称桌面字形精确校准全过。app已关，normal/restart-launch日志保留。自动GPUI证据不能填这三项桌面空白。
- **112629** 核心Local补全桌面PASS仅归 `completion-112629/results.log` 与 `chinese-path-quoted-draft.webp`：历史去重/git默认候选/quoted中文空格草稿与二次明确提交、实际cwd/目录/空结果/越界/双tab、CtrlR/F/#未配置/busy保护通过；SSH/SFTP/remote/approval未验。
- **110421** 三项核心PASS仅归原commandbar binary；可选mock pending/cancel未做。**104950** entry/SSH/stty通过仅归原binary，drag仍未验。所有旧artifact/hash/mtime/manifest/HOME/log不改；34777/38233等旧端点退役，不重用作本轮服务。

### Parent-only isolated protocol service + normal app（不得接外网/真实key）

执行者未自启GUI。仅父使用新目录；本地协议服务是明确的合成测试服务，不是官方debug服务或AI智力验收。先手动启动服务并Read其endpoint（不输出token/headers/body，只记匿名请求计数）：

```bash
root=/workspace/omnipanel-native-mvp/native-provider-gui-20261113-122450
mkdir -p "$root/home" "$root/data" "$root/tmp"
bin=/workspace/omnipanel-native-mvp/dist/omnipanel-native-provider-20261113-122450
env HOME="$root/home" TMPDIR="$root/tmp" OMNIPANEL_NATIVE_HOME="$root/data" \
  "$bin" --serve-provider-protocol > "$root/protocol-server.log" 2>&1 &
protocol_pid=$!
# Read protocol-server.log 获取本轮 http://127.0.0.1:随机高端口/v1。
# 合成public token（不是正式凭据，只在masked字段输入）：
# PUBLIC-LOOPBACK-NOT-A-REAL-KEY-20261113
# Models: public-tools / public-text / public-401 / public-drop / public-timeout / public-late
```

另启normal app，不设test/mock，不给它生产配置或真实token：

```bash
env -u OMNIPANEL_NATIVE_TEST_MODE -u OMNIPANEL_NATIVE_AI_MOCK \
  -u OMNIPANEL_NATIVE_FIXTURE_INPUT_TRACE -u OMNIPANEL_NATIVE_COMPLETION_ROOT \
  SHELL=/bin/bash HOME="$root/home" TMPDIR="$root/tmp" \
  OMNIPANEL_NATIVE_HOME="$root/data" OMNIPANEL_NATIVE_BIN="$bin" \
  GPUI_X11_SCALE_FACTOR=1.5 OMNIPANEL_NATIVE_CLIENT=1024x576 \
  /workspace/omnipanel-native-mvp/scripts/run-omnipanel-native.sh
```

### 至多三项新provider GUI脚本（全部是本地协议验收，非真实AI智力）

1. **正常配置/保密/零自动网络：** 更多操作→AI Provider配置，provider只用openai-compatible，endpoint只填刚打印的本轮127.0.0.1 URL，model public-tools、timeout30；masked字段输入上述合成token，确认显示掩码。先取消，重开key空；无JSON保存/无PTY输入/服务无request计数。再填并保存，只有非secret配置落盘，服务仍无请求；label显示model。非法provider/URL带userinfo/空model/timeout0应可见拒绝。不要试任何外网默认地址或正式账户。
2. **明确AI→真实流→逐tool审批：** 命令栏明确提交 `# 请验证本轮公开协议两步工具`，见实际PUBLIC协议思考/中文🙂流式文字和第一printf提案，服务request#1，但批准前无PTY/history写。点击同意并执行后真实PROVIDER-FIRST/exit0，tool_result随下一HTTP请求#2，第二提案单独等待批准；取消第二步，不能出现第二步实际PTY输出/history、不能有第三请求。提案文字不是stdout，不把合成服务说成模型智力验收。
3. **错误/取消/重启/原回归smoke：** 同endpoint改model public-401、public-drop、public-timeout（timeout1）逐项保存不请求，明确提交才出现脱敏401/断流/超时，无mock替答/PTY执行。可用public-late或public-timeout+timeout30做Stop/关闭未批准卡；若操作太晚不算取消PASS，跨tab/gen迟到主要已有自动证据，桌面未做要标未验。清除key草稿→取消仍保留内存key；清除并保存后请求未发送。关闭app同新root重启，非secret恢复但key空、未发送；再补public token才可请求。普通Shell/CtrlR仅草稿/CtrlF/设置补全旧保护作smoke，不借114633或112629实拍给本版带绿。结束关闭本轮app/PTY并 `kill "$protocol_pid"`，保留本轮匿名日志/截图。

## 历史114633初交：已冻结settings纵切（其后GUI partial/core已回，以上归档为准）

`dist/omnipanel-native-settings-20261113-114633`；SHA256 `91ec376012a66bd62d2c120dc8927265849783e39901715f2e162a1e829f8aaf`；mtime **2026-11-13 11:45:08.178707886 +08:00 (Asia/Shanghai)**；201897152 bytes。manifest `native-settings-artifact-20261113-114633.json`。

正常入口：终端右侧「更多操作」→ **终端设置 · 字体/补全范围**，不是测试flag/夹具页面。四个真实字段是已安装等宽字体family、旧版字号11/12/13/14/15/16/18、行高倍率1.2–1.8、绝对本地补全根。保存才应用；取消/Escape不落地；重置只改本页草稿，仍须保存，不动历史/连接/AI/系统。面板在小viewport内可滚动。字体不存在/非等宽、非法字号/行高、相对/不存在/非目录/整个文件系统根均清楚拒绝；不安装字体。正常UI字体/toolbar/24px蓝色操作样式、CSD和minimum策略不改。

字体与行高应用到实际VT字形节点、同一真实TextLayout字体、测得M advance/cell width、行高、cursor位置/高度、滚动与选区命中、viewport重新测量及实际PTY resize；不是只改toolbar数字。设置为独立native根下非secret `terminal-settings.json`，原子保存/重启恢复，不读生产 `.omnipd`/dotfiles/keyring。兼容默认保留已验native **DejaVu Sans Mono12px / 17px行高**，不是偷偷把官方Cascadia13/1.6强加到旧布局；官方字体已安装时可选，其他已安装等宽字体也可输入。保存字体卸载后的重启会明确fallback到已安装DejaVu/Liberation/Cascadia之一，设置页显示有效字体和提示，不自动改写保存值。

补全不再env-only：首次无scope明确禁用，按正常设置UI输入一个明确目录并保存即可；仅canonical根内当前真实cwd目录的metadata，最多4096项→20路径，不递归、不读文件内容，不自动cd/选生产HOME/扫描全仓，范围外fail closed。UI可修改/清空并持久化。兼容 `OMNIPANEL_NATIVE_COMPLETION_ROOT` 若存在则**优先于保存值**（空值禁用、非法值禁用且不回落UI）；此时root字段只读并说明移除变量+重启，字体仍可独立保存，不伪装成UI范围生效。scope被纳入异步stamp，换scope会取消浮层且拒绝旧scope结果；tab/generation/cwd/draft/serial保护继续。SSH/SFTP路径仍明确unsupported，绝不拿LocalFS伪造远端。

本批自动证据：真实NativeApp/GPUI字段click/paste/Tab/Enter/Escape、更多操作正常菜单、非法字段/取消/保存/重置草稿、restart；transport内容无关计数证明设置输入/保存没有PTY input write（font resize可能引起合法SIGWINCH redraw，不冒充输入泄漏）。真实已安装 **CosmicTextSystem**，并非GPUI Noop字体：DejaVu12的cell **7.22461×17.00000** / viewport **110×36** → Liberation Mono18 / line1.8的cell **10.80176×32.40000** / viewport **73×19**；真实 `stty size` 为 **19 73**，真实stdout `METRIC甲` 在新geometry上鼠标选取通过，实际TextLayout宽与M advance一致、resolved font id改变。正常UI从禁用启用生成的公开scopeA、实际cd后读真实中文/空格文件名；scopeB保存后旧scopeA真实异步候选拒绝，cwd仍在A时明确越界，实际cd到B后只见B文件；重启加载B范围和新字体。保留route/history/search/多tab/生成高端口SSH全套回归。

完整串行 **core17 / services108 / native52 + build**，新固定artifact的 **settings/completion/commandbar/search/history/sessions/legacy 七项exact checks EXIT0**。exact settings只测非secret配置/目录metadata，实际字体/PTY证据来自上述GPUI真实字体测试，不以headless数字假装绘制。legacy的top paste+Enter→q仍false，不能把历史专用自检true当全应用能力。日志 `dist/native-settings-work-20261113/final-{ai-core,services,native,build}.log`、`final-real-font-gpui.log`、`exact-*.log`；flags仍是 `CARGO_TARGET_DIR=target-rs199 CARGO_INCREMENTAL=0 RUSTFLAGS='-C debuginfo=0' cargo +stable … --offline -j1`，测试 `-- --test-threads=1`。最早一次core package-selector拼写错误保留在 `final-core.log`，更正后core17全过，不隐去失败日志。

**仍未齐，不称全settings/100%：** cursor style/blink、scrollback上限、copy-on-select、paste/auto-ls/主题/ligature等其他旧终端设置未接UI，保留原native行为；完整SFTP、路径缓存/~展开/独立filter/fuzzy高亮/@资源/AI历史/用户模板库仍缺。官方useTerminal当前只在初始化读取字体，本native有意提供受测的即时应用adapter，不声称官方已有同样live订阅。新binary桌面字体观感/小窗/SSH字体resize仍待独立GUI；Windows/系统IME/真实云/生产连接未验。没有自启GUI、发布、修改官方baseline或读生产凭据。

### 证据归属：旧binary严格冻结，不给新版本带绿

- **112629 核心Local补全桌面PASS（仅归此binary）**：已读 `/workspace/verify-shots/completion-112629/results.log` 与 `chinese-path-quoted-draft.webp`。实际历史A重复去重+B、git默认候选不执行、`space 中文.txt`接受成带quote草稿且第二次明确提交才PUBLIC-A；public-a/folder仅inside/public-b仅only-b、cd只目录、空结果Enter/Tab不提交/范围外拒绝、两tab cwd/draft隔离、CtrlR/F smoke、#未配置和busy sleep时cat+Tab不提交均PASS。**SSH/SFTP/remote/approval未验**；仅normal app，父确认已关无PTY残留。其旧env-only描述与启动命令只归112629；不能给本settings binary带绿。
- **110421** 三项核心桌面PASS仅归 `commandbar-110421/` 的 `results.txt`、`19-ssh-output-exit1.webp`：Local粘贴→明确Enter中文exit0/按钮exit1、CtrlR只草稿、NL/#/agent未配置不执行、!!plan拒绝、busy阻止且保留draft/CtrlC130、history排除被阻命令、normal genericSSH乙🙂exit1与Local丙🙂exit0各自隔离。可选mock pending/cancel没做，不带绿；38233及app/PTY已清。
- **104950** entry/resize/保存不连接、masked cancel重开空、rejectpin→acceptremember、真实SSH-OK-104950/SSH-RECONNECTED和各settled viewport stty通过仅归 `entry-resize-104950/`。drag仍未验（origin未移动，不确证回归）；34777已退役。102103/103833历史/搜索验收继续只归各自binary。
- 五个旧binary/hash/mtime/manifest保持原值；旧HOME/log/dist无写入；无外部源码写入被发现。本次TestPlatform/headless不是桌面实拍PASS。

### Parent-only isolated launch — normal UI, no completion envflag

仅父独立验，不由源码writer启动。使用全新目录，不复用112629及更早HOME/log/端口。以下文件是本轮人工公开测试数据，不是产品硬编码候选：

```bash
root=/workspace/omnipanel-native-mvp/native-settings-gui-20261113-114633
mkdir -p "$root/home/public-a/folder" "$root/home/public-b"
printf 'PUBLIC-A\n' > "$root/home/public-a/space 中文.txt"
printf 'PUBLIC-INNER\n' > "$root/home/public-a/folder/inside.txt"
printf 'PUBLIC-B\n' > "$root/home/public-b/only-b.txt"
env -u OMNIPANEL_NATIVE_COMPLETION_ROOT \
  -u OMNIPANEL_NATIVE_TEST_MODE -u OMNIPANEL_NATIVE_AI_MOCK \
  -u OMNIPANEL_NATIVE_FIXTURE_INPUT_TRACE \
  SHELL=/bin/bash HOME="$root/home" OMNIPANEL_NATIVE_HOME="$root/data" \
  OMNIPANEL_NATIVE_BIN=/workspace/omnipanel-native-mvp/dist/omnipanel-native-settings-20261113-114633 \
  GPUI_X11_SCALE_FACTOR=1.5 OMNIPANEL_NATIVE_CLIENT=1024x576 \
  /workspace/omnipanel-native-mvp/scripts/run-omnipanel-native.sh
```

### 至多三项GUI脚本（仅当前settings binary；禁止借旧图带绿）

1. **发现入口/禁用→真实scope：** normal命令栏`cat `→Tab应显示禁用/终端设置入口说明。Esc后「更多操作→终端设置 · 字体/补全范围」，填本轮`$root/home/public-a`绝对路径，先取消/Escape，确认没有生效/无PTY输入；再打开保存。明确执行`cd public-a`，`cat `→Tab应为实际`space 中文.txt`/folder；↑↓/Tab/Enter只填草稿、无stdout/history追加，第二次明确提交才cat出PUBLIC-A；空结果无执行。改root为public-b后旧A候选不得串入，未cd离A时范围外拒绝；明确`cd ../public-b`后只列only-b。不得列生产目录，不用env启用第一段。
2. **真实font/line-height/选区/stty：** 记录当前settled viewport的`stty size`，菜单打开设置，改已安装`Liberation Mono` /18 /1.8，保存后实际终端字形与行高/columns/rows应变；再明确执行stty，结果须匹配settled viewport而非套用自动测试110×36/73×19。输出公开`printf 'FONT甲🙂 end\n'`，拖选/复制实际字形，旧输出仍可查找/历史仍只草稿。可恢复DejaVu12/1.4166666对照；保持CSD/minimum/blue24px/compact，小窗滚动到保存/取消可达。字体保存会真实resize，可有SIGWINCH redraw，但字段文本不得输入PTY。SSH若本轮验证只用新建显式生成高端口服务，远端paths仍unsupported；没做则标未验，不重用旧34777/38233。
3. **非法/重置/重启/保护：** family不存在、字号999、行高NaN/0.5、相对/不存在/file/`/` root逐项应清楚拒绝且不改生效值；Tab/Enter/Escape/CtrlR/CtrlF/CtrlShiftN不得泄漏字段到PTY或打开背后模式。重置只改本页草稿→取消不影响既有设置，再正常保存合法值，关闭本轮app后同新root重启验证字体/root恢复。可另以同一个本轮公开目录设env覆盖检查root只读、优先级与空/非法fail closed（移除变量重启才恢复UI编辑）；未执行此分支则只记自动services优先级通过。既有普通NL/#/agent未配置和busy/审批保护不降级。分别记录当前binary/hash与截图，结束关闭本轮app/PTY/自建端口。

## 历史112629初交：已冻结真实命令栏补全（核心GUI后已回，以以上归档为准；旧env-only仅归该binary）

`dist/omnipanel-native-completion-20261113-112629`；SHA256 `35e701b5b960026879b5d92bbcfe2064501650493f366785d1e9006457e4d545`；mtime **2026-11-13 11:25:43.257801132 +08:00 (Asia/Shanghai)**；201614456 bytes。manifest `native-completion-artifact-20261113-112629.json`。

真实纵切：命令栏 **Tab打开**，当前会话已保存的Shell历史（既有SQL/index/fuzzy服务）与当前真实OSC cwd目录候选；路径场景抑制历史/模板，目录/文件按旧命令策略过滤、点文件规则、前缀/模糊评分、稳定去重和上限。↑↓环选，←→按页边界翻页，Shift+Tab前选，Tab/Enter/鼠标选择**仅填实际草稿**；Esc关闭保留字段焦点；Shift+Enter不触发候选接受/提交。空结果Enter/Tab不落Shell。接受时没有PTY write、stdout或历史记录，第二次明确提交才执行；按住Enter的重复事件也不能自动执行刚选草稿。

仅浮层打开才发起80ms延迟路径读取；tab+PTY generation+input+cursor+cwd+serial校验，取消/失焦/换tab隔离；已作废候选保留空浮层的no-submit屏障，避免“本想选候选”的Enter突然成为执行。CtrlR/CtrlF归既有history/find入口；浮层关闭时原↑↓历史浏览不变。Shell/AI/Plan三分类、未配置提示、busy/TUI/unknown和pending审批保护保留；AI/Plan输入不作Shell候选。SDK Root在raw capture前消费Tab，故使用**仅当前window真实命令字段**的pre-binding interceptor，配合同一事件raw-capture屏障，不能让↑↓又去browse_history；不拦截认证字段或直通PTY。
**真实边界，不是全齐：** LocalFS只列显式 `OMNIPANEL_NATIVE_COMPLETION_ROOT` canonical范围内的当前请求目录（最多4096目录项→20路径，合并最多30候选），不递归、不读文件内容、控制字符名/符号链接省略，范围外fail closed；未设置root可见禁用，绝不退回生产HOME或仓库。`~`展开/环境变量/完整shell AST、目录缓存、旧浮层独立过滤框与fuzzy字符高亮、@workspace资源、AI历史与用户命令库未迁移；本批输入字段本身可实时筛选。**SSH/SFTP paths显式unsupported，不用LocalFS伪造远端结果**。旧 `templateProvider.ts` 实际只有固定常用命令和git/docker/npm/pnpm/yarn子命令，本批逐项移植这些官方默认值，不扫描PATH或读取任何生产/用户模板配置；不声称完整用户库。Rust Unicode标量/UTF8坐标和名称顺序不是JS UTF16/locale逐角等价。不是产品100%。
自动证据：生产NativeApp/SDK Input实际click/type→候选绘制→↑↓/ShiftTab/Tab/Enter/Esc/←→/mouse→实际draft；真实PTY/SQLite历史去重、输入过滤、空结果不执行、带空格中文名quote和cursor、实际cd换cwd、双真实Local tab延迟结果错投拒绝及generation拒绝；另有真实generated pinned SSH path unsupported与pending关闭补全。共享transport内容无关write-attempt计数证明接受不曾尝试写PTY（resize输出不冒充写入）；接受片段实际recv为空、history不增。exact completion还在明确第二次提交后cat真实中文文件验证quote可执行。完整串行core17/services106/native51 + build、六项exact binary checks均EXIT0；legacy top paste+Enter→q仍false，历史-only自检字段不代表全应用能力。这是TestPlatform/headless，不是桌面实拍。

日志：`dist/native-completion-work-20261113/final-{core,services,native,build}.log` 与 `exact-{completion,commandbar,search,history,sessions,legacy}.log`。flags：`CARGO_TARGET_DIR=target-rs199 CARGO_INCREMENTAL=0 RUSTFLAGS='-C debuginfo=0' cargo +stable … --offline -j1`，测试 `-- --test-threads=1`；仅新隔离HOME/TMPDIR/public目录、真实PTY和新生成高端口SSH。执行者未自启GUI、未发布、未改baseline/生产凭据/host22/Windows/cloud/系统IME。
### 已回桌面归档：严格只归旧 binary，不继承给新补全版

- **104950（父11:08 Asia/Shanghai归档）**：已读 `/workspace/verify-shots/entry-resize-104950/results.txt`、`generic-ssh-printf-and-stty.webp`。normal侧栏新建SSH、Ctrl+Shift+N、save不connect、masked cancel后重开空、reject pin再accept+remember、真实generic SSH `SSH-OK-104950` / `SSH-RECONNECTED` 通过。Local stty 初25 93 / max39 135 / restore25 93 / resize25 62 / 新PTY25 62，SSH初连与重连25 93，均对应settled viewport。**drag仍未验**：一次(760,35)→(830,90)，X11 origin仍(0,0)，宽1536→1200；不确证逻辑回归，不为它打断新功能。34777与app已清理。
- **110421（父11:22 Asia/Shanghai归档）三项核心PASS**：已读 `/workspace/verify-shots/commandbar-110421/results.txt`、`19-ssh-output-exit1.webp`。Local粘贴不提交→Enter中文stdout/exit0，按钮printf+false实际exit1；CtrlR仅草稿。普通NL/#/agent均未配置不执行，!!plan明确拒绝；busy PUBLIC标记被拦且draft保留，CtrlC真实130，history不含NL或被阻止命令。normal generic SSH本轮38233：SSH乙🙂 exit1与Local丙🙂 exit0，输出/历史各自隔离。**可选mock pending/cancel本轮没做，不能带绿**；模型仍未配置。两app/PTY/38233清理，密码日志脱敏。
- 102103历史、103833搜索已验结论继续仅归各自binary；103833 find/history聚焦时不能直接互切仍须Escape。本批不改这项低优先缺口。旧产物/hash/manifest/HOME/log不写入，新补全版GUI一律待父独立验。

### Parent-only launch with new isolated HOME and explicit public completion scope

No GUI was launched by the executor. Do not reuse the104950/110421 roots/logs or retired34777/38233 endpoints. Create actual public files for this new acceptance, not runtime canned candidates:

```bash
root=/workspace/omnipanel-native-mvp/native-completion-gui-20261113-112629
mkdir -p "$root/home/public-a/folder" "$root/home/public-b"
printf 'PUBLIC-A\n' > "$root/home/public-a/space 中文.txt"
printf 'PUBLIC-INNER\n' > "$root/home/public-a/folder/inside.txt"
printf 'PUBLIC-B\n' > "$root/home/public-b/only-b.txt"
env -u OMNIPANEL_NATIVE_TEST_MODE -u OMNIPANEL_NATIVE_AI_MOCK \
  -u OMNIPANEL_NATIVE_FIXTURE_INPUT_TRACE \
  SHELL=/bin/bash HOME="$root/home" OMNIPANEL_NATIVE_HOME="$root/data" \
  OMNIPANEL_NATIVE_COMPLETION_ROOT="$root/home" \
  OMNIPANEL_NATIVE_BIN=/workspace/omnipanel-native-mvp/dist/omnipanel-native-completion-20261113-112629 \
  GPUI_X11_SCALE_FACTOR=1.5 OMNIPANEL_NATIVE_CLIENT=1024x576 \
  /workspace/omnipanel-native-mvp/scripts/run-omnipanel-native.sh
```

### At most three GUI scripts for THIS completion binary

1. **Saved history, real picker and no execution:** normal mode→命令栏，明确执行两条不同公开 `printf 'COMP-HISTORY-A\n'` / `printf 'COMP-HISTORY-B\n'`，可重交一条；输入`printf`按Tab，看到实际去重历史；↑↓、ShiftTab导航，Enter/Tab分别只填字段，PTY/stdout/history不增；Esc保留草稿/焦点。输入`git `→Tab看官方defaults，←→翻页、mouse选择仍不执行。CtrlR仍是独立history，CtrlF为实际find，旧history/find互切先Esc。
2. **Real cwd / names / empty:** 明确提交`cd public-a`；输入`cat `→Tab应见实际`space 中文.txt`与folder，继续键入筛选再Tab/Enter填`cat 'space 中文.txt'`，不执行；第二次明确提交才出现PUBLIC-A。`cd folder`后`cat `→Tab只有inside，`cd ../../public-b`后只见only-b；`cat NO-PUBLIC-MATCH-9765`的空结果Enter/Tab不执行，Esc返回字段。`cd`本身Tab只列目录。范围外路径必须可见拒绝。父可记录真实图，不把自动TestPlatform当实拍。
3. **Isolation / remote / guards (new endpoints only if used):** 新Local tab在public-b，第一tab停public-a；快速输入路径/Tab后换tab，两边候选和draft不能串。若要验SSH，仅新建本批显式测试app的高端口并正常保存/认证/pin连接，SSH栏`cat `→Tab必须可见SFTP unsupported且无Local名字；不得重用旧端口。normal `#`/`/agent`及NL仍未配置不落Shell，busy/TUI/unknown/pending期间不把补全当授权；pending/cancel若本轮未做就继续明确未验。分别归档新binary、关闭本轮app/PTY/端口。

## Historical 20261113-110421 initial handoff (later GUI accepted above): ordinary commandbar

- Binary: `/workspace/omnipanel-native-mvp/dist/omnipanel-native-commandbar-20261113-110421`
- SHA256: `e0b8dd3e9bc1acffe1d2bbb5bfb7ed6b491bcd5d2f57ea6898d6a26aeacd3a53`
- mtime: **2026-11-13 11:04:21.081608351 +08:00 (Asia/Shanghai)**; 201071064 bytes. Filename is archive time; no old artifact was overwritten. Internal pre-word-boundary candidate110156 is retained, not current and never GUI-tested.
- Manifest: `native-commandbar-artifact-20261113-110421.json`; before-source snapshot `backups/commandbar-before-20261113-1057/`.
- Final serial **core17 / services103 / native49**, build EXIT0: `native-commandbar-work/final2-{core,services,native,build}.log`. Existing flags: `CARGO_TARGET_DIR=target-rs199 CARGO_INCREMENTAL=0 RUSTFLAGS='-C debuginfo=0' cargo +stable … --offline -j1`, tests `-- --test-threads=1`, one crate after another. Dedicated HOME/TMPDIR under `native-commandbar-work/`.
- Exact final binary `--self-test-commandbar`, `--self-test-search`, `--self-test-history`, `--check-real-sessions`, legacy `--self-test`, all EXIT0: `native-commandbar-work/exact2-{commandbar,search,history,sessions,legacy}.log`. New commandbar selfcheck shares the production writer and uses real Local plus newly generated/pinned high-port loopback SSH, actual UTF8 stdout, OSC exit0/1, command history per session and busy/unknown rejection. It is headless, not desktop proof. Legacy top paste+Enter→q remains false. History-only selftest's old `feed_search_implemented=false` field remains history-scoped.
- Frozen104950/103833/102103 binaries, manifests, HOMEs and logs untouched;104950 is still the parent's independent GUI task. No competing source writer/build. No self-GUI, Page, official debug service, production config/credential/host/22, cloud/Windows/system IME or release.

### Official source reuse and remaining boundaries

完成：命令栏普通 Shell 经字段 Enter /「执行 Shell」明确提交到当前真实 Local/SSH PTY；实际 stdout / OSC 退出码 / 当前 tab 的命令历史关联。不再把所有输入送 AI。分类取自只读旧0.8.58 `CommandInput.submit` + `commandInputRouting.ts`：先处理明确 `#` / `/agent ` AI 前缀，再按原 CJK/引号/意图短语/英文规则分流，其余 Shell；原 known verbs 集合不是执行白名单，未列出的程序/函数/复合命令仍可走 Shell。AI/NL 未配置仍显示未发送/未执行，不静默mock。按钮随意图显示「执行 Shell」或「请求 AI」。

保护：仅已连接、可信空闲、无TUI/未知状态、无AI活动/待审批时可提交；阻止时保留草稿。不覆盖/拼接已有直通PTY草稿；不注入粘贴控制字节。粘贴、编辑、历史选择仅填草稿不执行；成功实际写入后才清命令栏/记历史。busy/TUI按键与Ctrl+C继续原始PTY。待审批不能靠命令栏绕过；取消不执行提案，之后新的明确Shell提交仍可用。

边界：沿用旧版启发式，不是语义Shell解析器/安全白名单，歧义NL/路径仍可能误判，请用`#`或`/agent `明确AI意图；不声称所有JS/Rust Unicode空白角落完全一致。`!!plan`工作流面板未迁移，会可见拒绝并保留草稿、不落Shell。无旧版`ssh …`自动打开配置截获、全局actionStore队列策略、auto-ls/navigation增强、完整block/output/exit持久化；当前历史仍命令/cwd-only，退出码来自当前tab真实OSC、不是伪造/完整历史checkpoint。未知/无集成SSH提示符请用直通；补全与Windows/PowerShell多行分支未迁移，CtrlR/CtrlF直接互切仍须Escape。现有设计/搜索/历史/SSH入口/尺寸修复保留。

Official source mapping (read-only `/workspace/omnipanel-docker-check/fixed`,0.8.58):

1. `CommandInput.tsx:432–474` submit order → `S/commandbar.rs::commandbar_intent`: trim, explicit `#` / `/agent ` → AI, `!!plan` → unsupported visible notice, original classifier → AI or Shell. `commandInputRouting.ts` and original tests → same verb/intent lists and CJK/path/paired-quote/interactive-prompt/English heuristics in original order, preserving JavaScript ASCII word-boundary semantics. This is not a new whitelist; unknown custom executable/function/pipeline still defaults Shell. All ambiguous strings are not magically safe or semantically understood. Use explicit AI prefixes when appropriate.
2. `useTerminalTabDockPane.handleSendCommand`, `executeTerminalCommand.requestTerminalExecution` user source/`requireApproval:false`/per-tab sender → native active `TabId` routing with connected/trusted idle/no active AI/no pending guards. No automatic approval is given to an AI proposal. Global actionStore policy/queue, `ssh …` config interception and auto-ls/navigation augmentation are not migrated.
3. `hooks/useTerminal.sendCommand` + `formatPtyCommandInput` POSIX branch → `format_posix_command` and `write_commandbar_shell`: UTF8 bytes, CRLF/CR normalization and POSIX per-line CR on **explicit** submit only, actual shared `SshLink` Local/SSH. Rust `commands/terminal.rs::write_terminal` / `commands/ssh.rs::ssh_write` map by named actual backend session; native uses the existing extracted transports, never a fake echo/demo path. Windows/PowerShell multiline branch is out of scope; multiline field editing is not desktop-accepted.
4. Native actual VT stdout and `ShellPromptTracker` OSC133 exit stay in that session; successful write records its command/cwd in the existing per-session history. Exit/output are **not** persisted as full TerminalBlock checkpoints, and ordinary commands do not become simulated AI result cards. Full source SHA map is in the manifest.

Normal app emits no fixture input audit; `audit_input` remains fixture-mode-only. Per-tab drafts/history and current-session isolation are retained. New regex is a direct dependency already available offline; Cargo.lock is updated accordingly. No basic completion was opportunistically half-implemented.

### Actual input regressions, not handler-only tests

- GPUI real production NativeApp+SDK Input field click, clipboard paste without PTY/history write; Enter gives actual Local UTF8 `命令栏甲🙂` stdout/exit0, button gives actual stdout/exit1; recorded command equals the submitted string in that session. Success clears field only after write. NL and explicit `#` / `/agent ` show unconfigured notice and do not enter shell or history. Unknown/TUI retains draft; real `sleep30` then raw Ctrl+C returns130.
- A synthetic pending approval card blocks commandbar Enter; actual **取消** click does not execute proposed bytes or create history. A later different explicit Shell command works, so completed ApprovalSlot presence does not permanently block the bar. Existing history fill/paste/selection are still draft-only.
- Two current tabs: actual Local and generated fingerprint-pinned SSH. Real field→Enter/button produces exact UTF8 on the intended PTY, real remote exit1 and own history; no marker writes to the other PTY. This test attaches actual transports to TestPlatform because its scheduler cannot be awakened by Tokio; it does not claim the complete normal SSH settings/auth GUI chain.
- Temporarily restoring old all-AI commandbar behavior makes the actual field test fail with `actual UTF8 stdout ""` (`before-shell-route.log`, EXIT101). Final fixed native49 passes. Existing modal/search/history/entry/resize GPUI tests remain included.

### THIS binary launch — parent only, new isolated HOME/native roots

Do not interrupt104950 or point this binary at its HOME/log. Schedule this candidate separately when appropriate; executor did not start or wait for GUI.

Normal real Local, model unconfigured:

```bash
mkdir -p /workspace/omnipanel-native-mvp/native-commandbar-gui-20261113-110421/home
env -u OMNIPANEL_NATIVE_TEST_MODE -u OMNIPANEL_NATIVE_AI_MOCK \
  -u OMNIPANEL_NATIVE_FIXTURE_INPUT_TRACE \
  SHELL=/bin/bash HOME=/workspace/omnipanel-native-mvp/native-commandbar-gui-20261113-110421/home \
  OMNIPANEL_NATIVE_HOME=/workspace/omnipanel-native-mvp/native-commandbar-gui-20261113-110421/data \
  OMNIPANEL_NATIVE_BIN=/workspace/omnipanel-native-mvp/dist/omnipanel-native-commandbar-20261113-110421 \
  GPUI_X11_SCALE_FACTOR=1.5 OMNIPANEL_NATIVE_CLIENT=1024x576 \
  /workspace/omnipanel-native-mvp/scripts/run-omnipanel-native.sh
```

Optional separately labeled test app, **only for a new synthetic SSH server / approval demonstration**, not a model success:

```bash
mkdir -p /workspace/omnipanel-native-mvp/native-commandbar-test-gui-20261113-110421/home
SHELL=/bin/bash HOME=/workspace/omnipanel-native-mvp/native-commandbar-test-gui-20261113-110421/home \
OMNIPANEL_NATIVE_HOME=/workspace/omnipanel-native-mvp/native-commandbar-test-gui-20261113-110421/data \
OMNIPANEL_NATIVE_BIN=/workspace/omnipanel-native-mvp/dist/omnipanel-native-commandbar-20261113-110421 \
OMNIPANEL_NATIVE_TEST_MODE=1 OMNIPANEL_NATIVE_AI_MOCK=1 \
GPUI_X11_SCALE_FACTOR=1.5 \
/workspace/omnipanel-native-mvp/scripts/run-omnipanel-native.sh
```

Use only the **new log's** `[native-explicit-test-server] endpoint=127.0.0.1:<fresh-high-port>`, synthetic `mvp`/`mvp-test`. Do not reuse43341/43495 or take over104950's live endpoint. Never user host/22/key. Close this candidate's own apps and verify its port cleanup after acceptance.

### At most three parent GUI scripts for110421

1. **Normal Local field→real Shell:** terminal mode menu→**命令栏**. Paste `printf '%s\n' '命令栏甲🙂'` into the bottom field; no PTY output or history yet. Button must read **执行 Shell**. Press Enter, expect real stdout and footer exit0; field clears. Enter `printf '%s\n' '命令栏乙'; false`, click **执行 Shell**, see stdout and actual exit1. Ctrl+R must show those commands in this session; history fill remains draft-only (no automatic execute). If a direct-terminal draft exists, submission must visibly refuse instead of appending/overwriting it.
2. **AI/safety without accidental shell:** in the normal unconfigured app submit `帮我解释当前输出`, then `# printf SHOULD-NOT-RUN` and `/agent explain output`: **请求 AI**, visible未发送/未执行, no shell/history. `!!plan public goal` must visibly refuse as not migrated, not execute. Submit `sleep 30` as Shell; bar must not accept a second command while busy, Ctrl+C stays raw and returns130. For a pending approval demonstration use only the separately labeled mock test app: while its card is pending, commandbar Enter must not bypass it; cancel must not execute the proposal. These are not cloud/model PASS.
3. **Current synthetic SSH vs Local, exact UTF8:** from the normal app's visible **新建 SSH…**, save the new test-app high port and explicitly connect/verify pin using synthetic auth. In that **normal app's SSH tab** use commandbar to submit `printf '%s\n' 'SSH乙🙂'; false` (button), observe actual stdout/exit1 and its history; Local tab must not get the remote marker. In Local submit `printf '%s\n' 'LOCAL丙🙂'` (Enter), check exit0 and isolation. Quick search/history retain smoke only, Escape before switching; report new-binary results separately, don't inherit102103/103833 or104950 pending items.

## Historical 20261113-104950 initial handoff (its GUI remains separately owned): normal SSH entry and actual initial PTY sizing

- Binary: `/workspace/omnipanel-native-mvp/dist/omnipanel-native-entry-resize-20261113-104950`
- SHA256: `881c90fccb91b5c5d61f8afe39202e452bba67667ab7f7322249c7ca30472127`
- mtime: **2026-11-13 10:49:09.799157183 +08:00 (Asia/Shanghai)**; 200850016 bytes. Filename 10:49:50 is archive time, not mtime.
- Manifest: `native-entry-resize-artifact-20261113-104950.json`; before-source snapshot `backups/entry-resize-before-20261113-1046/`.
- Full serial suites **core17 / services100 / native46** and build passed. `native-entry-resize-work/final-{core,services,native,build}.log`. Build: `CARGO_TARGET_DIR=target-rs199 CARGO_INCREMENTAL=0 RUSTFLAGS='-C debuginfo=0' cargo +stable build --offline -p omnipanel-native -j1`; tests same env with `-- --test-threads=1`, one crate at a time. Isolated HOME/TMPDIR only.
- Exact archived binary `--self-test-search`, `--self-test-history`, `--check-real-sessions`, legacy `--self-test` all EXIT0; `native-entry-resize-work/exact-{search,history,sessions,legacy}.log`. These use real Local PTY and generated high-port loopback SSH only; no user host/22/key/production settings. Legacy top paste+Enter→q remains false. The history-only selfcheck's older `feed_search_implemented=false` field is not an application search capability report.
- Frozen103833/102103 binary hashes/mtimes/manifests/HOMEs/logs untouched. No competing source writer/build was found. Executor did not start a GUI or wait on desktop results. No Page, official debug server, release, Windows, cloud or system IME change.

### Root cause, changes and actual regression evidence

**Entry:** old header plus center-click opens the dialog on GPUI TestPlatform (`before-plus.log`, EXIT0); the reported desktop no-dialog/no-tooltip failure is **not reproduced**, so no invented CSD failure diagnosis. Top + now has a bounded 28×24 logical hit area and retains its tooltip. A clear **新建 SSH…** text button is added in the normal session sidebar **below the CSD titlebar**, plus **Ctrl+Shift+N**. All routes use `open_connection_settings` and focus the name field. The disconnected empty pane did not draw the TerminalView, so its focus handle had no dispatch path for the shortcut; a separate actual root `shell_focus` now receives focus in that state. The failed pre-fix real shortcut regression is retained in `focused2.log`.

Real NativeApp/SDK mouse/input test clicks the new visible button, types each field, clicks **保存配置（不连接）**, asserts only metadata changed (still one Local session, no auth/dial), clicks the saved sidebar row twice (one disconnected SSH tab only), then clicks its visible **连接 SSH…** and edits/cancels the masked auth field. It also tests Ctrl+Shift+N on that disconnected pane. This is not merely a call to the handler. Test metadata port24568 is never dialled; no standing server or reusable credentials. The separate exact sessions check uses newly generated ports and covers password/PEM/pin/reconnect/failure backend paths. **The full normal-app password→fingerprint→shell desktop chain remains parent-pending**, not passed by the fixture's own Connect button or by these headless tests.

**Size race:** `launch_session` captured initial cols/rows (100×28), then asynchronously awaited a connection. The viewport could already call `apply_resize` and store93×25 without a transport. Old completion replaced VT with captured100×28, attached a still100×28 PTY and never reconciled it; later `apply_resize(93,25)` returned early because the session fields already said93×25. `install_connected_link` now runs only after the existing generation/cancel guard, resizes the **actual link** to the latest per-tab term_cols/term_rows **before Ready**, and creates the VT at those same latest dimensions. Resize failure closes the link and reports failure, not Ready. No toolbar spoofing.

The regression starts a real Bash PTY with stale100×28 and sets pending layout93×25, invokes the same production completion installer, verifies actual `stty size` output25 93; later actual resize gives19 71; close rejects writes; a freshly spawned PTY reconnect adopts the latest size. Temporarily omitting completion resize gives actual28 100 and fails (EXIT101 in `before-completion-resize100.log`); restored final native46 passes. GUI actual `stty` still must be checked on this new binary.

Only `app.rs`, `app_input_regression.rs`, and `shell/chrome.rs` changed (last file adds inert saved-row hit selector). `titlebar.rs`, `window_layout.rs`, `search_ui.rs`, `history_ui.rs`, `terminal_view.rs`, theme, selection, document and compact-result controls remain byte-identical to103833. Search/history direct cross-shortcut switching is intentionally deferred; Escape before switching remains required.

### CSD: read-only hit-path check, no drag logic change

`titlebar.rs::bar` draws a30-logical-pixel titlebar with separate logo and **titlebar-empty-drag** zones; session header/tabs/control regions are not blank-drag targets. Empty-drag mouse-down remembers position; held left move of ≥3 logical pixels dispatches the existing native `WindowAction::Move`. Maximize controls/double-click path were not changed. The parent's102103 picture has window top at y20; trying to start at(720,20) plausibly hits the **top resize border**, not the visible titlebar blank center. This is inconclusive, not a confirmed CSD regression. No claim of a new desktop drag PASS.

For the next check obtain the current window/client bounds and scale, find the visible blank strip **to the right of the last tab/+ and to the left of minimize/maximize/close**, then use its center vertically (roughly content-top +15 logical pixels, converted using the actual scale/frame inset). Do not use absolute y20 or assume the screenshot and device-pixel coordinate systems are equal. In the provided1280×800 evidence image the top is y20 and the blank strip center is about y35; that is an **image-relative illustration only**, not a hardcoded next-window click. Record both before/after actual window bounds.

### 已结束的父桌面验收：只归对应 binary（2026-11-13 Asia/Shanghai）

- **102103 历史 PASS**：真实三条命令；Ctrl+R 三条→`printf` 模糊两条；Enter 只填草稿不执行；↑↓恢复 DRAFT；未配置 NL 不入历史；第二 tab 一条独立删除不影响第一 tab 三条；重启第一 tab 三条保留；normal Local/test identity 隔离及进程端口清理通过。证据 `/workspace/verify-shots/history-102103/`（`normal-launch.log`、`normal-relaunch.log`、`test-launch.log`、`history-after-restart.webp`）。
- **102103 阻塞**：normal 顶部＋多次精确点击没开配置/无 tooltip，所以未保存合成 SSH 目标、尚未到认证/指纹；不能把 fixture 自己的连接按钮当 normal generic SSH PASS。`csd-printf-stty.webp` / `csd-titlebar-blank-drag.webp` 中真实 `stty size=28 100`、toolbar 为93×25。max/restore 通过，但这轮 resize 拖动无效。drag 起点 `(720,20)` 与图中 window top y20 重合，可能点中边框，**不据此确证 CSD 回归，也不声称拖动已过**。
- **103833 查找核心 PASS**：父 10:50 Asia/Shanghai 报告，已读 `/workspace/verify-shots/search-103833/find-output-count-1-of-2-highlight.webp` 和 `find-next-2-of-2-scrolled.webp`，`normal-launch.log` 同目录。拆分命令两处输出、50行间隔，1/2→Enter2/2 实际滚到第二，Shift+Enter 实际滚回1/2；查询不入 PTY，Escape 恢复终端；Ctrl+R 填草稿不执行；AI kind 查未配置1/1、shell 无；sleep30 时 Ctrl+F raw `^F` 不开栏、Ctrl+C exit130，正常关闭无残留，未启 SSH。
- **103833 小缺口保留**：find 聚焦时 Ctrl+R 不直接切历史，history 聚焦时 Ctrl+F 不直接切查找，须先 Escape；两个框未同时显示。依优先级本批不改搜索/历史源码。上述 PASS 不套给新104950的桌面，也不把 normal SSH/未验项带绿。

### Launch THIS binary — parent desktop only, brand-new isolated roots

Normal (real Local, no test/mock):

```bash
mkdir -p /workspace/omnipanel-native-mvp/native-entry-resize-gui-20261113-104950/home
env -u OMNIPANEL_NATIVE_TEST_MODE -u OMNIPANEL_NATIVE_AI_MOCK \
  -u OMNIPANEL_NATIVE_FIXTURE_INPUT_TRACE \
  SHELL=/bin/bash HOME=/workspace/omnipanel-native-mvp/native-entry-resize-gui-20261113-104950/home \
  OMNIPANEL_NATIVE_HOME=/workspace/omnipanel-native-mvp/native-entry-resize-gui-20261113-104950/data \
  OMNIPANEL_NATIVE_BIN=/workspace/omnipanel-native-mvp/dist/omnipanel-native-entry-resize-20261113-104950 \
  GPUI_X11_SCALE_FACTOR=1.5 OMNIPANEL_NATIVE_CLIENT=1024x576 \
  /workspace/omnipanel-native-mvp/scripts/run-omnipanel-native.sh
```

Separate explicitly labeled test server app (do not reuse103833/102103 roots):

```bash
mkdir -p /workspace/omnipanel-native-mvp/native-entry-resize-test-gui-20261113-104950/home
SHELL=/bin/bash HOME=/workspace/omnipanel-native-mvp/native-entry-resize-test-gui-20261113-104950/home \
OMNIPANEL_NATIVE_HOME=/workspace/omnipanel-native-mvp/native-entry-resize-test-gui-20261113-104950/data \
OMNIPANEL_NATIVE_BIN=/workspace/omnipanel-native-mvp/dist/omnipanel-native-entry-resize-20261113-104950 \
OMNIPANEL_NATIVE_TEST_MODE=1 OMNIPANEL_NATIVE_AI_MOCK=1 \
GPUI_X11_SCALE_FACTOR=1.5 \
/workspace/omnipanel-native-mvp/scripts/run-omnipanel-native.sh
```

Read **that new launch log's** `[native-explicit-test-server] endpoint=127.0.0.1:<fresh-high-port>`. Synthetic account `mvp` / `mvp-test`. Never use closed43341 or43495,22, any user host/private key, or production HOME/config. Keep test process alive only for this acceptance, then close both apps and verify port/process cleanup.

### At most three parent GUI scripts for104950

1. **Normal visible entry → complete synthetic generic SSH chain:** in the normal app click session sidebar **新建 SSH…** (text button directly below titlebar; do not guess +). Optionally verify Ctrl+Shift+N as the alternate path. Fill public name,127.0.0.1, the **fresh test app high port**, user mvp, password auth; save **不连接**. Normal app must remain unconnected/no auth. Click its saved **SSH · name** row twice: one target tab, visible target and **连接 SSH…**. Click it; type/Tab/paste a distinct public test value into the masked field, replace with mvp-test; check fingerprint and **reject first** (no shell). Connect again and explicitly accept/remember the fresh displayed pin; run public `printf`, disconnect/reconnect and confirm. Do not count the test app's built-in fixture tab as this normal generic SSH chain.
2. **True sizing, not toolbar-only:** immediately on normal Local Ready run `printf 'SIZE-LOCAL\n'; stty size`; compare actual `rows cols` with toolbar `cols×rows` and viewport log / new `[terminal-connected-size] ... transport_resize=ok`. Maximize/restore, and if possible resize the actual client, then repeat `stty size`. Disconnect/reconnect Local and repeat; on the accepted generic SSH tab repeat `stty size` too. Report real values, including any disagreement; never call textual toolbar agreement alone a PTY pass. Keep Ctrl+C and close/port cleanup smoke.
3. **CSD from actual bounds only, plus narrow retain:** locate actual visible titlebar empty strip center using the procedure above (not top border y20); hold left and move≥3 logical pixels, record before/after window bounds. Max/restore are known102103 PASS but this drag is still pending; do not change logic based on an edge click. Quick Ctrl+R history and Ctrl+F search retain smoke only; Escape before switching. Keep102103 history and103833 search evidence separately attributed; this is not a full rerun or product100%.

## Historical 20261113-103833 initial handoff (later desktop result above): visible terminal/document feed-search vertical slice

- Binary: `/workspace/omnipanel-native-mvp/dist/omnipanel-native-search-20261113-103833`
- SHA256: `4736617008d099ebb6e7cabf40c827ae0ae3548fc3410b2b597aef7f380f28ee`
- mtime: **2026-11-13 10:38:08.871181598 +08:00 (Asia/Shanghai)**; 200836408 bytes. Filename archive time 10:38:33 is not mtime.
- Manifest: `native-search-artifact-20261113-103833.json`. Source snapshot before this slice: `backups/feed-search-before-20261113-102841/`. Frozen 102103 binary/manifest/log/HOME were not overwritten (SHA256 `fa46c2596ae497c441124cadae89881e6b7ca3f574647465b039dfc280bf0e15`, mtime 2026-11-13 10:20:39.013574221 +08:00). No git checkout/commit, no official debug server, no production SSH/22 or credentials.
- Full serial offline suites: **core17 / services100 / native43 passed**; `native-search-work/test-ai-core.log`, `test-app-services2.log`, `test-native-full.log`, GPUI focused `gpui-focused4.log`. Build: `native-search-work/build.log`, existing stable/target-rs199/incremental0/debuginfo0/-j1.
- Exact new binary checks: `--self-test-search`, `--self-test-history`, `--check-real-sessions`, explicit legacy `--self-test`, all EXIT0; `native-search-work/exact-{search,history,sessions,legacy}.log`. Real local PTY + this process's synthetic high-port SSH only. `--self-test-history` JSON still contains the older history-scoped field `feed_search_implemented=false`; document search is covered by `--self-test-search` and the new GPUI regression. Legacy top paste+Enter→q still **false**; no cloud/model acceptance.
- One added NativeApp/SDK Input GPUI TestPlatform test (plus the four retained history/modal/NL/sessions regressions) covers: Ctrl+F opens the find bar not history; paste query never writes the PTY; two far-apart visible output occurrences; Enter/Shift+Enter wrap; necessary document scroll; Escape restores terminal focus; kind=AI does not count shell text and does count the visible unconfigured notice; busy Ctrl+F stays raw and Ctrl+C still reaches the real PTY. Automatic UI tests do not prove desktop rendering.

### What was actually delivered

Official 0.8.58 sources were read only from `/workspace/omnipanel-docker-check/fixed`: `FeedSearchBar.tsx`, `feedSearchModel.ts`, `feedSearchHighlight.ts`, `TerminalBlockFeed` search wiring, `scrollTerminalBlockIntoView.ts`, and `search-terminal` (Mod/Ctrl+F) in `frontend/src/stores/shortcutsStore.ts` / `frontend/src/hooks/useGlobalShortcuts.ts`. Native units are what is actually drawn: reflowed PTY snapshots, the live VT suffix, and visible AI/followup card text (user text, the unconfigured notice, expanded thinking, visible followup labels). A nonempty query counts case-insensitive Unicode-scalar substring occurrences in document order; empty query still lists each passing unit, matching official unit-level empty-query behavior. Enter is next, Shift+Enter is previous, both wrap; Escape closes and restores terminal key focus; the toolbar action **查找文档  Ctrl+F** is disabled while busy. Current unit background `0xfff7d6`, current occurrence cells `0xffe58a` (existing selection `0xd7e9ff` still wins). The find bar is not a history-style modal: PTY input is fail-closed only while the query field is focused. Follow-tail is suppressed while the bar is open so jump-to-match is not overwritten.

**Search boundaries (real gaps):** the ephemeral alt-screen/busy/TUI grid is not in the haystack; Ctrl+F is not consumed there, and an open find bar is closed so it cannot swallow raw keys. Collapsed thinking, compact execution-detail sections that are not expanded, and hidden OSC/protocol capture payloads are excluded. Official feed search can hide non-matching blocks; native does **not** hide unmatched PTY rows. `failedOnly` applies to AI results with a nonzero exit; raw Pty snapshots have no structured status. Offsets are Unicode scalars, not official UTF-16. The document is not 1:1 official `TerminalBlock`s. Header-button parity beyond the toolbar item is not claimed.

Command history (Ctrl+R, persistence, scopes), the visible disconnected **连接 SSH…** entry, the unconfigured AI notice, and the existing light CSD/minimum/selection/compact-result chrome are retained. `theme.rs` and `terminal_document.rs` stay byte-identical to the 102103 freeze. `terminal_view.rs` gained the highlight helper. Several other previously frozen chrome files were rustfmt-only (import order / brace wrapping) at 10:35:33 Asia/Shanghai after the slice compiled; no logic edits; the archived binary was built after that rustfmt.

Parent 102103 GUI processes observed during this work were left running and untouched. No competing source writer was found.

### Normal launch — parent desktop only, no test flags/mock, do not reuse 102103 HOME

```bash
mkdir -p /workspace/omnipanel-native-mvp/native-search-gui-20261113-103833/home
env -u OMNIPANEL_NATIVE_TEST_MODE -u OMNIPANEL_NATIVE_AI_MOCK   -u OMNIPANEL_NATIVE_FIXTURE_INPUT_TRACE   SHELL=/bin/bash HOME=/workspace/omnipanel-native-mvp/native-search-gui-20261113-103833/home   OMNIPANEL_NATIVE_HOME=/workspace/omnipanel-native-mvp/native-search-gui-20261113-103833/data   OMNIPANEL_NATIVE_BIN=/workspace/omnipanel-native-mvp/dist/omnipanel-native-search-20261113-103833   GPUI_X11_SCALE_FACTOR=1.5 OMNIPANEL_NATIVE_CLIENT=1024x576   /workspace/omnipanel-native-mvp/scripts/run-omnipanel-native.sh
```

Use this new isolated HOME/native root only. Do not point it at 102103, 095755 or production homes. Startup is real Local; model remains 未配置. No GUI was launched by this executor.

### Explicit labeled test launch — separate synthetic server/mock identity

```bash
mkdir -p /workspace/omnipanel-native-mvp/native-search-test-gui-20261113-103833/home
SHELL=/bin/bash HOME=/workspace/omnipanel-native-mvp/native-search-test-gui-20261113-103833/home OMNIPANEL_NATIVE_HOME=/workspace/omnipanel-native-mvp/native-search-test-gui-20261113-103833/data OMNIPANEL_NATIVE_BIN=/workspace/omnipanel-native-mvp/dist/omnipanel-native-search-20261113-103833 OMNIPANEL_NATIVE_TEST_MODE=1 OMNIPANEL_NATIVE_AI_MOCK=1 GPUI_X11_SCALE_FACTOR=1.5 /workspace/omnipanel-native-mvp/scripts/run-omnipanel-native.sh
```

Use the **fresh** `[native-explicit-test-server] endpoint=127.0.0.1:<random-high-port>` from this launch log, synthetic `mvp`/`mvp-test`; never reuse 43495 or choose 22/user hosts. This is labeled test SSH/mock, not cloud/model success. Close both apps/test PTYs after acceptance.

### At most three parent GUI scripts for THIS binary (do not inherit 102103 pending shots)

1. **Visible output find, no PTY leak, real jump/scroll:** in the normal Local app print a public marker only in output (split the literal in the typed command, e.g. `printf 'SEARCH-''ALPHA\n'`), add enough padding lines, then print the same marker again. Ctrl+F (or 操作菜单→查找文档) must open the find bar, not history. Paste/type `SEARCH-ALPHA` in the query; the typed text must not appear as a PTY command-not-found. The count must be the two visible outputs (command text that does not contain the contiguous needle must not inflate it). Enter / Shift+Enter must move between the far-apart hits and actually scroll; Escape must restore terminal focus with no leftover query in the shell line. Then Ctrl+R must open history with the find bar closed, and Ctrl+F must do the reverse.
2. **Kind filters, unconfigured notice, busy/TUI boundary:** submit a Chinese NL while the model is 未配置; open find, query `未配置`, set kind=AI and confirm the notice is a hit; kind=shell must not count it. Confirm hidden compact execution details / capture payloads are not found if you can see they are collapsed. Run `sleep 30` so the pane is busy; Ctrl+F must stay raw (bar closed), Ctrl+C must recover. Do not expect alt-screen/TUI contents (vim/less/etc.) to be searchable.
3. **Narrow retained regressions only:** Ctrl+R history recall/fill-without-execute still works on a public command; a saved SSH tab still shows **连接 SSH…** (do not use a real host/22); the unconfigured notice and Local title remain; CSD/min/selection/compact-result smoke only. Do not treat 102103 pending desktop items, 095755 shots, blank-drag failure, or top paste+Enter→q as passed on this binary.

## Historical 20261113-102103: command-history vertical slice + visible SSH connection entry

- Binary: `/workspace/omnipanel-native-mvp/dist/omnipanel-native-history-20261113-102103`
- SHA256: `fa46c2596ae497c441124cadae89881e6b7ca3f574647465b039dfc280bf0e15`
- mtime: **2026-11-13 10:20:39.013574221 +08:00 (Asia/Shanghai)**; 200599240 bytes. Filename archive time is not mtime.
- Manifest: `native-history-artifact-20261113-102103.json`. Source snapshot: `backups/history-search-before-20261113-100520/`; final source hashes: `native-history-work/source-freeze.json`. No git checkout/commit or old dist replacement. Frozen095755 binary/manifest/GUI/HOME/log were not touched.
- Full serial offline suites: **core17 / services95 / native42 passed**; `native-history-work/final-{core,services,native}.log`. Build: `final-build.log`, existing stable/target-rs199/incremental0/debuginfo0/-j1.
- Exact new binary checks: `--self-test-history`, `--check-real-sessions`, explicit legacy `--self-test`, all EXIT0; `native-history-work/exact-{history,sessions,legacy}.log`. Real localPTY + this process's synthetic high-port SSH only. Legacy top paste+Enter→q still **false**; no cloud/model acceptance.
- Four actual NativeApp/SDK Root/Input GPUI TestPlatform tests (no desktop) now cover persistent history draw/input, cursor-at-end recall, query clipboard focus/no-PTY leakage, matched list navigation/real scroll, Escape/fill focus, two independently spawned real PTYs/tab scopes, reopening a fresh app over the same SQL file, scoped delete/confirmed clear, approved-vs-cancelled writes, and retained SSH fields/unconfigured/busy Ctrl+C. The newly visible SSH **连接 SSH…** button is actually clicked to open the masked auth dialog. Automatic UI tests do not prove desktop rendering or the entire auth→pin→shell GUI chain.

### What was actually delivered

**History service reuse:** extracted the official0.8.58 `crates/omnipanel-store/src/terminal_history.rs` and `storage.rs` migration v22 SQL, retaining transaction/upsert/load/sanitize/retention/scoped-remove/session-clear/all-clear methods, not bootstrapping official Storage. Native source: `S/terminal_history.rs`, `S/terminal_history_checks.rs` (`S=crates/omnipanel-app-services/src`). Adapter precreates a mode0600 dedicated `$OMNIPANEL_NATIVE_HOME/terminal-history.sqlite3`, enables foreign keys and secure deletion. This is **only internal terminal command-history storage, not enabling/extending the deferred database module**. Normal GUI now intentionally has this one history SQLite file; fixture SQLite is still test-mode-only. `normal_no_server_db=true` in the transport selfcheck means normal AppServices does not seed/start the fixture DB/server; it is not a claim that this GUI has no history file.

**Capture boundary:** record command/cwd only after successful trusted-idle shell submission or an approved actual PTY write. Busy/TUI/unknown bytes, passwords/PEM/passphrase fields, unapproved/cancelled AI proposals, unconfigured NL and command-bar drafts are not recorded. No terminal output, credential field or AI thread is persisted (`payload={}`, status `submitted`, no invented success/exit code). The existing PTY editable-line resolver was factored and reused verbatim so cursor/readline edits and lagging echo share the exact Enter-routing line. Common secret-shaped assignments/private-key markers and leading-space opt-out are excluded. This is not a general shell-secret detector: do not put secrets literally in shell commands.

**UI and scope:** `N/history_ui.rs` (`N=crates/omnipanel-native/src`) uses real SDK Input/list/ScrollHandle and Root capture. At trusted idle, Ctrl+R or terminal operations→命令历史 opens/focuses history; fuzzy query ports old `commandHistoryIndex.ts`/`fuzzyMatch.ts`, case-insensitive newest dedup, empty query50 / query100. ↑↓/Ctrl+R navigates and scrolls the selected actual row. Enter/填入终端 explicitly fills a **直通 shell draft**, no CR/Enter and no automatic execution; Escape restores correct terminal/commandbar focus. Command-bar ↑↓ ports old draft-save/restore/reset behavior; drafts and browse state are per-tab. The command bar itself is still the older AI-only submit route, **not full old shell/NL routing**: to rerun a history shell command, use the explicitly labeled fill-to-terminal action, review, then manually Enter.

Default first tab per connection uses stable `native:<connection-id>:main` history identity across app restart; additional concurrent tabs get unique IDs. Default browse is the current session, never merged across tabs/connections. The history panel can explicitly select other persisted sessions of the **same connection** only; removal and confirmed clear apply to the displayed session; the separately labeled global clear requires a second click and affects all connections. Retention remains official24 sessions/200 blocks (bounded1..100/20..500). This native history-only identity adapter is explicit; it does not pretend to restore old PTYs, tab layout or terminal output. Generic SSH with unknown/nonintegrated prompts remains raw PTY and does not get fabricated app-history capture.

**SSH discoverability repair:** the transport/auth/pin service was already wired, but the disconnected pane only said 未连接 and the actual Connect action was an unlabeled toolbar icon. Every disconnected pane (even with retained document history) now displays its actual target plus an obvious **连接 SSH…** / **连接本地终端** button; connecting state offers **取消连接**. Save still only writes metadata. A real GPUI click on that button opens the existing masked auth dialog; no socket is opened by saving/opening a saved SSH tab. Existing `open_or_focus_connection` already finds an existing saved connection tab; repeated helper calls are regression-tested to keep one tab. The `+` action intentionally creates another tab. The parent's observed repeated-tab interaction is not retroactively called passed: repeat the exact sidebar interaction on the new binary.

### Explicit remaining boundary: terminal/feed search is NOT implemented

This delivery takes the permitted complete **command-history vertical slice first**, not two shallow mock interfaces. Old `FeedSearchBar.tsx` + `feedSearchModel.ts` are a separate block search: shell command/output/cwd or visible AI thread/reasoning; all/shell/ai and failed-only filters; block-ID match count, Enter/ShiftEnter next/previous with wrap, Escape close. `TerminalBlockFeed.tsx:1099–1157` filters renderable blocks and calls `scrollTerminalBlockIntoView`; empty-query navigation has separate focus rules. **The history query is not that terminal-output search. No fake search bar, terminal match counts, terminal match jumps, alt-screen search or hidden-protocol-detail search is claimed.** Full block/output/AI checkpoint restoration, configurable history policy/persist switch, readline-dotfile import, completion, fuzzy character highlighting and full commandbar routing also remain incomplete.

### 095755 parent desktop evidence (not inherited by this new artifact)

Parent report received **2026-11-13 10:15 Asia/Shanghai**: `/workspace/verify-shots/ui-blockers-095755/` (`normal-notice.webp`, `ssh-session-unconnected.webp`, `normal-launch.log`, `test-launch.log`). Both unconfigured NL routes showed explicit no-model/no-execution; Local title/no fixture-input passed; SSH fields accepted typing/Tab and save did not connect. Clipboard replacement was **not proved** because the pasted value was unchanged. New blocker: saved SSH remained 未连接 and the connection/auth entry was not discoverable, so password/fingerprint GUI was not reached. Synthetic port43495 was closed and must not be reused. Maximize/restore/resize/Ctrl+C passed; blank-titlebar dragging did not move the window and remains **not passed**, with no drag implementation change here. All new-artifact desktop checks below are pending;093712,094311 and095755 evidence remain separate.

### Normal launch — parent desktop only, no test flags/mock

```bash
mkdir -p /workspace/omnipanel-native-mvp/native-history-gui-20261113-102103/home
env -u OMNIPANEL_NATIVE_TEST_MODE -u OMNIPANEL_NATIVE_AI_MOCK \
  -u OMNIPANEL_NATIVE_FIXTURE_INPUT_TRACE \
  SHELL=/bin/bash HOME=/workspace/omnipanel-native-mvp/native-history-gui-20261113-102103/home \
  OMNIPANEL_NATIVE_HOME=/workspace/omnipanel-native-mvp/native-history-gui-20261113-102103/data \
  OMNIPANEL_NATIVE_BIN=/workspace/omnipanel-native-mvp/dist/omnipanel-native-history-20261113-102103 \
  GPUI_X11_SCALE_FACTOR=1.5 OMNIPANEL_NATIVE_CLIENT=1024x576 \
  /workspace/omnipanel-native-mvp/scripts/run-omnipanel-native.sh
```

Reuse **this same normal HOME/native root** when explicitly testing history across restart; do not point it at095755 or production homes. Startup is real Local; model remains 未配置. No GUI was launched by this executor.

### Explicit labeled test launch — separate synthetic server/mock identity

```bash
mkdir -p /workspace/omnipanel-native-mvp/native-history-test-gui-20261113-102103/home
SHELL=/bin/bash HOME=/workspace/omnipanel-native-mvp/native-history-test-gui-20261113-102103/home \
OMNIPANEL_NATIVE_HOME=/workspace/omnipanel-native-mvp/native-history-test-gui-20261113-102103/data \
OMNIPANEL_NATIVE_BIN=/workspace/omnipanel-native-mvp/dist/omnipanel-native-history-20261113-102103 \
OMNIPANEL_NATIVE_TEST_MODE=1 OMNIPANEL_NATIVE_AI_MOCK=1 \
GPUI_X11_SCALE_FACTOR=1.5 \
/workspace/omnipanel-native-mvp/scripts/run-omnipanel-native.sh
```

Use the **fresh** `[native-explicit-test-server] endpoint=127.0.0.1:<random-high-port>` from this launch log, synthetic `mvp`/`mvp-test`; never reuse43495 or choose22/user hosts. This is labeled test SSH/mock, not cloud/model success. Close both apps/test PTYs after acceptance.

### At most four parent GUI scripts for THIS binary

1. **History real commands/recall:** in normal Local run `printf 'HISTORY-ONE\n'` and `printf '历史二\n'`. Ctrl+R must focus the query, paste a different public query, see genuine matching commands, ↑↓/Ctrl+R list selection/scroll. Enter fills the real terminal draft only; no execution until your later Enter. Escape must return correct focus. In commandbar mode ↑↓ must browse this session only and restore the previous draft; editing a recalled command appends at its cursor end. Do not mistake its still-AI-only submit for a full commandbar shell route.
2. **Persistence + scopes:** restart using the exact same isolated normal HOME/native root; Ctrl+R shows the default session's commands. New Local tab runs `echo SECOND-TAB`; current-session browsing must not silently contain the first tab. Explicit same-connection history-session selection may browse the other session. Delete one selected record/confirm clear of one displayed session, restart and verify the other session still exists. Do not use global-clear except intentionally against this isolated acceptance root.
3. **Discoverable SSH vertical path:** start the separate explicit test app above and read its fresh high port. In normal app save that synthetic endpoint only; no auth/connect at save. Click the saved sidebar entry twice and inspect tab count/current target. The disconnected pane must visibly offer **连接 SSH…**; click it, type/Tab/paste a distinct value in the masked field, then use the synthetic password. Reject the fingerprint first (no shell); reconnect and explicitly accept verified public pin, run a public `printf`, disconnect and reconnect. This new full GUI chain is pending, not proven by backend tests. No actual user host/22/key.
4. **No leakage + narrow retained regressions:** submit Chinese NL with model 未配置; visible no-send/no-execution notice and Local title must remain, and that query must not enter command history. Run `sleep 30`; Ctrl+R must stay raw foreground input, Ctrl+C must recover/exit130, no AI. Resize/maximize/restore/CSD/footer/selection smoke only; keep the separate blank-drag failure and top paste+Enter→q gap marked unpassed.

## Historical095755 UI-blocker artifact (desktop evidence attributed below)

- Binary: `/workspace/omnipanel-native-mvp/dist/omnipanel-native-ui-blockers-20261113-095755`
- SHA256: `962e9910e5b3bc9d907fc9b9c3a9823d2bb50363b020e3eeb93e7b4c064e8619`
- mtime: **2026-11-13 09:57:24.730064065 +08:00 (Asia/Shanghai)**; 200067040 bytes. Archive time in filename is not mtime.
- Manifest: `native-ui-blockers-artifact-20261113-095755.json`; old dist artifacts preserved. Backup before changes: `backups/before-ui-blockers-20261113-0954.tar.gz`.
- Full serial suites: **AI core17 / services89 / native40 passed**, `native-ui-blockers-final-suite.log`. Native40 includes two actual production NativeApp + SDK Root/Input draw/input regressions using real isolated local PTYs, not an imitation dialog or a formula test.
- The old unconditional modal keydown stop was temporarily restored: actual clicked field stayed `SSH` after Ctrl+A + typing; regression failed. `native-ui-blockers-before-modal-fix.log` preserves that reproduction. Fixed source was restored; final tests pass.
- Exact archived binary `--self-test-sessions` and explicit legacy `--self-test` both EXIT0: `native-ui-blockers-dist-095755-{sessions,legacy}.log`. All SSH remains this process's synthetic ephemeral loopback test server, not user hosts/22; no external model call. **Legacy paste+Enter then top q remains false**, even though overall legacy check exits0.
- Titlebar/window_layout/terminal_controls/document_selection/terminal_document remain byte-identical to094311. The only chrome helper change is an inert test geometry selector for fields. No system IME or GUI was started by this executor.

### Three root causes and repairs

1. **SSH fields:** both modal sheets unconditionally called `stop_propagation` for every keydown. GPUI needs the unconsumed default event to deliver normal typed text; focus rings alone were not proof of editing. Now only Escape is consumed; Root terminal fallback already yields to modal/field focus. The terminal input and paste event entry points additionally reject late/stale terminal events while a modal is open. Opening settings focuses its first field. Actual tests cover mouse focus, typing, Ctrl+V, Tab, marked-text composition, masked copy/cut protection, Escape/cancel, config save without opening a session, and no field text in the real PTY. Password/passphrase inputs are cleared on cancel; only metadata is persisted.
2. **False SSH-test titles/audits:** the old `session_tab_title` helper hard-coded `SSH 测试` for nonempty requests, including Local. It now retains the caller's actual connection identity; generic connections use `SSH · name`, Local stays `本地终端`, and only explicit test records carry test identity. Fixture input/paste/audit logs are gated on explicit fixture mode, not the request's words.
3. **Invisible unconfigured model:** the async error only updated `ai_notice` and `self.status`, neither rendered in the chronological card/terminal footer. Now unconfigured requests produce an immediate per-turn application notice: **AI 未配置，未发送给模型、未执行命令**. It is actually drawn inline and survives later turns; it is not fake model text or a command result. Trusted-idle passthrough still clears the editable shell line without Enter; external command-bar Enter shows the same notice. Busy/unknown/TUI rejects AI dispatch, and the original raw PTY keys/Ctrl+C path remains. No fallback model/mock/echo is enabled.

### Evidence belongs to each binary

- **093712:** parent desktop screenshots `/workspace/verify-shots/real-sessions-093712/{normal-real-local.png,ssh-settings.png}` + `launchlog.txt` prove real Local boot/no SQLite, public commands/cwd/stty, Ctrl+C exit130, 25x62→39x135 resize and tab isolation/close. They also prove the three blockers: fields not editable, incorrect SSH-test title and no visible unconfigured notice. Its plain prompt is not the later PS1 repair.
- **094311:** SHA256 `518bade16faf65146bbc5a9439185b6167d37b3a6b32c45a3df9006593d37d80`, mtime **09:43:11.583258907 +08:00 (Asia/Shanghai)** on2026-11-13. Prior automatic17/88/38 and exact sessions/legacy checks belong to it; safe Bash/no-profile/no disk history/real colored PS1 and disconnect cleanup are retained, not reimplemented here. No093712 screenshot proves094311 UI success.
- **095755:** initial fixes and automatic17/89/40 + exact checks above. Parent later passed the three old blockers, but did not reach password/fingerprint because the disconnected connection entry was undiscoverable; clipboard replacement and blank dragging were not passed. See the current section for attribution. The 102103 history artifact and this 103833 search artifact each need their own desktop acceptance; not full terminal parity or 100%.

## Normal GUI launch (real local shell, no test mode or mock)

Only parent desktop tools should start/operate the GUI. Existing shell-home is intentional; it avoids reading real dotfiles, production config or private keys during acceptance.

```bash
mkdir -p /tmp/omnipanel-native-ui-gui-095755/home
env -u OMNIPANEL_NATIVE_TEST_MODE -u OMNIPANEL_NATIVE_AI_MOCK \
  -u OMNIPANEL_NATIVE_FIXTURE_INPUT_TRACE \
  SHELL=/bin/bash HOME=/tmp/omnipanel-native-ui-gui-095755/home \
  OMNIPANEL_NATIVE_HOME=/tmp/omnipanel-native-ui-gui-095755/data \
  OMNIPANEL_NATIVE_BIN=/workspace/omnipanel-native-mvp/dist/omnipanel-native-ui-blockers-20261113-095755 \
  GPUI_X11_SCALE_FACTOR=1.5 OMNIPANEL_NATIVE_CLIENT=1024x576 \
  /workspace/omnipanel-native-mvp/scripts/run-omnipanel-native.sh
```

Normal starts real local shell automatically. Expected labels: 本地终端 / Local, model 未配置. No fixture SSH or SQLite file is created. This does **not** mean an external AI provider can be configured yet: current actual cloud registry/UI/credentials/provider path remains unimplemented, and no fallback echo/mock is substituted.

## Explicit historical test GUI launch (labeled SSH test server and mock)

```bash
mkdir -p /tmp/omnipanel-native-ui-test-095755/home
SHELL=/bin/bash HOME=/tmp/omnipanel-native-ui-test-095755/home \
OMNIPANEL_NATIVE_HOME=/tmp/omnipanel-native-ui-test-095755/data \
OMNIPANEL_NATIVE_BIN=/workspace/omnipanel-native-mvp/dist/omnipanel-native-ui-blockers-20261113-095755 \
OMNIPANEL_NATIVE_TEST_MODE=1 OMNIPANEL_NATIVE_AI_MOCK=1 \
GPUI_X11_SCALE_FACTOR=1.5 \
/workspace/omnipanel-native-mvp/scripts/run-omnipanel-native.sh
```

Expect 测试模式 / SSH测试会话 / 本地模拟AI labels; test-mode terminal may require clicking Connect as before. Do not call this a user SSH server or a cloud AI model. SQLite stays only in this explicit test mode; database migration is deferred.

## At most three parent desktop scripts (new binary only)

1. **Normal Local + both unconfigured routes:** use the normal launch above. At actual idle enter `请用中文解释什么是本地终端`; inspect the inline **AI 未配置/未发送/未执行** notice and title starting 本地终端, no mock success or shell execution. Switch to 命令栏, type `请检查当前目录`, Enter: same visible notice, input consumed, no execution. Even the historical public fixture sentence must not change Local into SSH测试 or emit fixture-input logs in normal mode.
2. **SSH fields and safe auth:** open plus/settings; click/type name, host, high port and username, Ctrl+V and Tab between them. Save must only add metadata, not connect. For a live flow use only the endpoint printed by the separate explicit-test-mode app above (127.0.0.1 random high port; synthetic mvp/mvp-test). Open that config, verify masked typing/paste; Cancel must clear credentials without PTY leakage. Reopen, first reject the public fingerprint, then reconnect/accept and run a public `printf`; no real host/22/real key/password. Settings and actual auth/fingerprint GUI are not yet accepted merely because transport tests passed.
3. **Foreground/design smoke and shutdown:** in normal Local run `sleep 60`, Ctrl+C, public `printf` + `stty size`; no AI dispatch while busy. Quick CSD drag/maximize/restore and resize smoke confirms title/footer/selection design is intact. Close both isolated windows and ensure only their sessions are cleaned up. Do not count the known top/q gap as fixed.

## Known functional gaps

Search (still absent in current history slice); full block/output/AI-history restoration; completion/path/templates; terminal/font/cursor settings; dock/split panes; automatic SSH reconnect policy; SSH pool/monitor UI; tmux UI; SFTP/file transfers/tools; provider registry/configuration and real cloud stream; full ShellAgent observing/autocontinue/tool registry/editing/ask-user/web tools. The extracted lower-level Rust source is reuse groundwork, not delivered end-to-end parity. IME/complex TUI/extreme scrollback and background-daemon cleanup are not exhaustively accepted.
