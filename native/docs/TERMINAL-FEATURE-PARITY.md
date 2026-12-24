# Terminal feature parity — 真实功能复刻，不是外观通过表

2026-11-13，Asia/Shanghai。用户t42/t43要求继续复刻；当前是第一批真实会话迁移，**没有全功能完成**。

## 当前 20261122-150642：设置 Cancel/Escape 不写盘、不应用（Asia/Shanghai；新 GUI 待父，不继承 143828 Cancel 为 PASS）

产物 `dist/omnipanel-native-settings-cancel-20261122-150642`；SHA256 `ddce911fbd9c7ea3041ed1e403484cf87f69a230728a1f0c5a7eaaf917ee5227`；mtime **2026-11-22 15:06:42.142347722 +08:00 (Asia/Shanghai)**；203195664 bytes。manifest `native-settings-cancel-artifact-20261122-150642.json`。官方只读基线仍为 v0.8.70 / `47655232c315c7fa18d63890e6f21bd725b651d6`。**不是 100%。** 执行者未自启 GUI、未上用户 Windows、未改 143828 冻结产物。

修复要点：`close_terminal_settings`（取消按钮与 Escape）只丢弃草稿，把面板字段恢复为 `applied`，不调用 `store::save`，不应用字体/光标/闪烁/回滚；若活光标或 VT cap 曾偏离已保存值则拉回 `applied`。取消的 mousedown/click 都 `stop_propagation`。只有「保存并应用」才写盘并应用到运行时。页脚按钮 hit 框在自动测试中不重叠。未重做已批准浅色终端/CSD/蓝 24px/紧凑结果，未改状态栏间隔号。

自动回归：`settings_cancel_and_escape_discard_draft_without_write_or_apply` 覆盖「已有已保存设置时改草稿后取消/Escape，文件内容与 mtime、applied、活光标、回滚上限、重开面板均保持取消前已保存值」；无文件的首次取消不创建 JSON；随后明确保存仍生效。native 56（+1）通过；八项隔离 exact CLI 全 EXIT 0。**本产物桌面 Cancel 仍是 UNVERIFIED，不继承 143828 的 Cancel FAIL，也不把该项标成桌面 PASS。**

## 历史 20261122-143828：官方 0.8.70 基线对照 + 光标样式/闪烁/回滚行数 + russh nodelay（Asia/Shanghai；独立 GUI mixed，Cancel FAIL）

只读官方基线 `/workspace/omnipanel-official-v0.8.70`，tag **v0.8.70**，commit `47655232c315c7fa18d63890e6f21bd725b651d6`（与发布页 target 一致），published 2026-11-21T18:52:34Z（上海时间 **2026-11-22 02:52:34**）。来源为 commit-pinned tarball，sha256 `e42735f786a5fd4c5d7dfdfda744a303da5574d0e16058f327241d8c646fc9da`；树已 `chmod a-w`，本轮未在官方树改代码、未跑官方 debug/dev、未调已安装正式服务。盒内旧 docker 树 `/workspace/omnipanel-docker-check/fixed` 未覆盖（仍停在 0.8.58）。

父独立 GUI 证据 `/workspace/verify-shots/cursor-scrollback-143828/results.txt`：光标样式会真实变化（默认竖线）、闪烁开/关可见、回滚芯片默认 10000、明确保存与同隔离根重启恢复、普通 printf 与标题「本地终端」通过；**Cancel 明确 FAIL**（文案「保存才应用，取消不改」，但取消把草稿写入 JSON 并应用到活光标，关键截图 after-cancel-block-cursor.png、settings-after-cancel-reopen.webp、terminal-settings-after-cancel.json）。非法 2000 因只有芯片未桌面验证；闪烁周期目测约 1.9s，「保存后计时重启」未独立计时。状态栏间隔号仅记录。以上结论只归 143828，**不得继承到后续产物，尤其不得把 Cancel 写成已通过**。本轮未改该 binary/hash/mtime/manifest。

本版产物 `dist/omnipanel-native-cursor-scrollback-20261122-143828`；SHA256 `bbc18128bf3381fbeda02b342417e007fa2cfa360867fa923ae715424dac12ff`；mtime **2026-11-22 14:38:28.779109227 +08:00 (Asia/Shanghai)**；203185864 bytes。manifest `native-cursor-scrollback-artifact-20261122-143828.json`。编译 rustc **1.99.1**（`cargo +1.99.1`，当时 `+stable` 会落到 1.100.0）。**不是 100%。** 新 GUI 未由执行者启动，桌面观感待父；不把协议/设置自动测试写成智力或 Windows 官方版验收。

### 官方 0.8.58 → 0.8.70 终端相关差异与优先级

对照既有 parity 与官方 0.8.70 源：

| 范围 | 事实 | 对本 native 的优先级 |
|---|---|---|
| `frontend/src/modules/terminal`（109 文件） | 相对 docker 0.8.58 树仅行尾 CRLF/LF，无实质性终端行为 diff | 不重做已验收浅色终端/CSD/蓝 24px 主按钮/紧凑结果 |
| russh `client::Config.nodelay` | 0.8.70 官方 SSH 两处 Config 显式 `nodelay: true`（关 Nagle） | **本轮已迁**（`interactive_client_config()`，单元对照 russh 默认 false） |
| 终端设置 cursorStyle / cursorBlink / scrollback | 官方默认 bar、blink true、scrollback 10000（选项 1000/5000/10000/50000）；blink 为 1s step-end、半周期透明 | **本轮已迁到真实 VT/paint**（默认一致；非法 2000 拒绝且不写盘；主屏 history 实际裁剪；alt-screen 不另给历史；闪烁 500ms 半周期，保存后 generation 重启先亮） |
| 0.8.59 HIST 过滤、SFTP breadcrumb / rootPath | 0.8.58 前端已有，changelog 亦已记 SFTP rootPath | 非本轮新缺口；完整 SFTP/远端补全仍缺 |
| 0.8.63–0.8.64 SSH IdentityFile 导入 / vault 恢复 / 过期 connecting 状态 | 官方有；完整复刻需碰生产 `~/.ssh` / keyring，本轮禁止 | 推迟，不得读生产密钥 |
| 0.8.70 mesh/DERP/WireGuard、空间同步、阿里云、skills 同步、微信、数据库侧栏等 | 超出 native 终端对齐范围 | 不做本纵切 |
| GitHub tag v0.8.60 | 存在（`ff537b81…`），桌面资产列表里容易漏看；中间不是「没有 0.8.60 这个 tag」 | 记录事实，不改变本纵切 |

字体/字号/行高/作用域目录仍归历史 114633；本轮只补上当时未接线、且真正作用于 VT/绘制的三项。未改已批准外观，设置页芯片用分组/间距（块/竖线/下划线，开/关，1000/5000/10000/50000），不用间隔号作分隔。主壳状态栏仍有历史间隔号残留，本轮不重做已验收 chrome。

**仍未齐：** 完整 ShellAgent/Plan；SFTP/远端补全；gpuAccel/autoLs/tmux/自动重连（historyPersist 已迁入，桌面验收另记）；多 provider/secure store/官方 registry；官方 SSH 密钥导入与 vault；AI 冻结文档块在缩小 scrollback 时不回溯驱逐（主屏 VT cap 是真的）。114633/112629/110421/104950/122450 仍只归原产物与当时记录；122450 二进制在本轮 remount 后 `dist/` 中当前缺失，json 与 `verify-shots` 仍在，未改写、不假装二进制还在。

## 历史 20261113-122450：真实OpenAI-compatible配置 / 流式请求 / 逐tool批准（Asia/Shanghai；新GUI待父）

`dist/omnipanel-native-provider-20261113-122450`；SHA256 `71672a2b92061a8ef82158974925c964f07ec7d6343fb7c5486d4abb15495e09`；mtime **2026-11-13 12:22:01.357231759 +08:00 (Asia/Shanghai)**；203079928 bytes。manifest `native-provider-artifact-20261113-122450.json`。

正常入口：终端「更多操作→AI Provider配置 · 保存不联网」。当前只有真实接线的 `openai-compatible`，明确输入完整endpoint base URL、手动model、1–120秒请求超时、masked key；没有一排假provider/模型列表。已配置model显示在有界135px toolbar chip，保留24px蓝色/compact/CSD/minimum，原普通Shell/NL/#/agent/拒绝Plan与busy/TUI/unknown/审批保护仍在。保存/选择模型**不发请求、不探测外网**；只有明确提交的AI请求才调用真实client，无mock fallback。

非secret配置存独立native根 `ai-provider.json`；**key仅进程内存，重启必须重填**，不存JSON/SQLite/history/log，不读取生产配置/正式key/keyring，取消销毁masked字段草稿，重开为空；masked字段不能复制明文。key草稿清除→取消不清当前key，清除后保存才清内存。endpoint改变且未填新key会清掉旧key，防止把旧凭据带到新目标。未配置/空key仍可见未发送；URL禁止userinfo/query/fragment，HTTP只允许loopback IP、远端须HTTPS；无redirect/自动proxy/自动模型发现。配置改变停止未完成AI请求/未批准工具，不自动kill已经批准运行的PTY命令；不是安全钥匙串或RAM清零保证。

实际正常链路：`NativeApp::start_ai` → `ProviderConfig::backend` → **已提取官方OpenAiProvider**的真实headers/messages/model/tools/HTTP SSE → 已提取 `InternalOrchestrator::run_turn` → 原 `ApprovingToolExecutor/ApprovalSlot` → 真实terminal卡片逐tool按钮批准 → 当前会话真实PTY及OSC133有界输出捕获 → 原编排的后续tool_result请求。未批准不写PTY；第二步取消/关闭不会执行第二命令。思考/文本/错误进入实际timeline，tool参数须完整JSON command，不用fixture提示词推导冒充模型工具；含当前凭据的提案拒绝写PTY/history。取消停止消费并作废晚到回复，tab/request/PTY generation守卫保留。原同步IR callback的128事件队列过载明确fail closed，不静默丢字后继续执行；GPUI线程按16ms轮询生产接收队列，避免Tokio线程直接唤醒前台waker。

### 只读官方0.8.58来源与实际迁移范围

| 官方来源 | 本版实际复用/适配 | 未声称迁完 |
|---|---|---|
| `crates/omnipanel-ai/src/providers/openai.rs`、provider.rs、types/ir、routing | 既有S/omnipanel-ai-core OpenAiProvider+消息/tool serde+SSE IR；注入受限client/错误脱敏，修复跨chunk UTF8 | 非重写玩具echo client；其他provider未接 |
| `providers/{anthropic,ollama,model_list}.rs`、agent-source分支；`AiProviderRegistry` | 实读其独立协议/发现能力，仅保留单显式compatible配置 | 不调用discovery/模型列表，不冒称整个registry |
| `src-tauri/src/commands/ai.rs:611–633`、`ai_chat.rs:400–464` | 显式endpoint/model/key构造真实OpenAiProvider；native只存非secret/key仅内存 | 不复用生产keyring/代理/配置；不填sk-none代替空key |
| `frontend/src/stores/aiModelsStore.ts`（字段、add/upsert/persist、默认URL848） | N/provider_ui.rs + S/ai/configured.rs；明确单provider/手动model/保存不联网 | 不是多provider模型目录UI或appendV1自动发现 |
| 已提取 `InternalOrchestrator::run_turn`；官方 `inlineToolBridge.ts` 与 `shellAgent/loop.ts` | 扩展既有S/ai/official_loop.rs注入真实provider/model/身份，复用原ApprovalSlot、真实PTY捕获与下一轮tool_result；不另造agent业务循环 | 没搬全前端ShellAgent状态/observe/auto-continue、计划/其他工具 |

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

## 历史114633初交：已冻结settings纵切（其后GUI partial/core已回，以上归档为准）

`dist/omnipanel-native-settings-20261113-114633`；SHA256 `91ec376012a66bd62d2c120dc8927265849783e39901715f2e162a1e829f8aaf`；mtime **2026-11-13 11:45:08.178707886 +08:00 (Asia/Shanghai)**；201897152 bytes。manifest `native-settings-artifact-20261113-114633.json`。

正常入口：终端右侧「更多操作」→ **终端设置 · 字体/补全范围**，不是测试flag/夹具页面。四个真实字段是已安装等宽字体family、旧版字号11/12/13/14/15/16/18、行高倍率1.2–1.8、绝对本地补全根。保存才应用；取消/Escape不落地；重置只改本页草稿，仍须保存，不动历史/连接/AI/系统。面板在小viewport内可滚动。字体不存在/非等宽、非法字号/行高、相对/不存在/非目录/整个文件系统根均清楚拒绝；不安装字体。正常UI字体/toolbar/24px蓝色操作样式、CSD和minimum策略不改。

字体与行高应用到实际VT字形节点、同一真实TextLayout字体、测得M advance/cell width、行高、cursor位置/高度、滚动与选区命中、viewport重新测量及实际PTY resize；不是只改toolbar数字。设置为独立native根下非secret `terminal-settings.json`，原子保存/重启恢复，不读生产 `.omnipd`/dotfiles/keyring。兼容默认保留已验native **DejaVu Sans Mono12px / 17px行高**，不是偷偷把官方Cascadia13/1.6强加到旧布局；官方字体已安装时可选，其他已安装等宽字体也可输入。保存字体卸载后的重启会明确fallback到已安装DejaVu/Liberation/Cascadia之一，设置页显示有效字体和提示，不自动改写保存值。

补全不再env-only：首次无scope明确禁用，按正常设置UI输入一个明确目录并保存即可；仅canonical根内当前真实cwd目录的metadata，最多4096项→20路径，不递归、不读文件内容，不自动cd/选生产HOME/扫描全仓，范围外fail closed。UI可修改/清空并持久化。兼容 `OMNIPANEL_NATIVE_COMPLETION_ROOT` 若存在则**优先于保存值**（空值禁用、非法值禁用且不回落UI）；此时root字段只读并说明移除变量+重启，字体仍可独立保存，不伪装成UI范围生效。scope被纳入异步stamp，换scope会取消浮层且拒绝旧scope结果；tab/generation/cwd/draft/serial保护继续。SSH/SFTP路径仍明确unsupported，绝不拿LocalFS伪造远端。

### 本批只读0.8.58来源与迁移映射

| 官方真实来源 | 当前native纵切 | 未迁移/区别 |
|---|---|---|
| `frontend/src/modules/terminal/TerminalView.tsx:125–135`；该分支mock-only | 不拿mock当真实后端；实际迁移参照useTerminal | 无官方窗口/服务启动 |
| `frontend/src/hooks/useTerminal.ts:1894–1907` 实际xterm字体/行高初始化 | N/terminal_typography.rs、terminal_view.rs、document_selection.rs、search_ui.rs；真实font测宽/实时VT+PTY resize | 官方只见初始化字体读取；native新增受测live adapter |
| `frontend/src/stores/settingsStore.ts` terminal fields/defaults/setTerminalSettings/persist subset | S/terminal_settings.rs，native-only JSON，明确保存/取消/重置范围 | 官方Cascadia13/1.6对比native兼容DejaVu12/17px，不隐瞒差异 |
| `frontend/src/modules/settings/SettingsPanel.tsx:1764–1860`；`components/settings/FontFamilySelect.tsx` | N/settings_ui.rs，真实installed-monospace校验、旧sizes、可用line-height；正常更多操作菜单 | 原select改为可校验输入/已安装候选提示；cursor/blink/scrollback 在当时尚未接线（20261122-143828 已接到 VT/paint，见当前节） |
| 旧scoped pathProvider/native canonical checks | 保存的scope+env显式优先、scope异步stamp | UI scope是补齐native产品入口，不假称旧官方同一设置 |

本批自动证据：真实NativeApp/GPUI字段click/paste/Tab/Enter/Escape、更多操作正常菜单、非法字段/取消/保存/重置草稿、restart；transport内容无关计数证明设置输入/保存没有PTY input write（font resize可能引起合法SIGWINCH redraw，不冒充输入泄漏）。真实已安装 **CosmicTextSystem**，并非GPUI Noop字体：DejaVu12的cell **7.22461×17.00000** / viewport **110×36** → Liberation Mono18 / line1.8的cell **10.80176×32.40000** / viewport **73×19**；真实 `stty size` 为 **19 73**，真实stdout `METRIC甲` 在新geometry上鼠标选取通过，实际TextLayout宽与M advance一致、resolved font id改变。正常UI从禁用启用生成的公开scopeA、实际cd后读真实中文/空格文件名；scopeB保存后旧scopeA真实异步候选拒绝，cwd仍在A时明确越界，实际cd到B后只见B文件；重启加载B范围和新字体。保留route/history/search/多tab/生成高端口SSH全套回归。

完整串行 **core17 / services108 / native52 + build**，新固定artifact的 **settings/completion/commandbar/search/history/sessions/legacy 七项exact checks EXIT0**。exact settings只测非secret配置/目录metadata，实际字体/PTY证据来自上述GPUI真实字体测试，不以headless数字假装绘制。legacy的top paste+Enter→q仍false，不能把历史专用自检true当全应用能力。日志 `dist/native-settings-work-20261113/final-{ai-core,services,native,build}.log`、`final-real-font-gpui.log`、`exact-*.log`；flags仍是 `CARGO_TARGET_DIR=target-rs199 CARGO_INCREMENTAL=0 RUSTFLAGS='-C debuginfo=0' cargo +stable … --offline -j1`，测试 `-- --test-threads=1`。最早一次core package-selector拼写错误保留在 `final-core.log`，更正后core17全过，不隐去失败日志。

**仍未齐，不称全settings/100%：** （114633 当时记录）cursor style/blink、scrollback上限其后由 143828 接到 VT/paint；copy-on-select、paste/auto-ls/主题/ligature等其他旧终端设置仍未接UI；完整SFTP、路径缓存/~展开/独立filter/fuzzy高亮/@资源/AI历史/用户模板库仍缺。官方useTerminal当前只在初始化读取字体，本native有意提供受测的即时应用adapter，不声称官方已有同样live订阅。新binary桌面字体观感/小窗/SSH字体resize仍待独立GUI；Windows/系统IME/真实云/生产连接未验。没有自启GUI、发布、修改官方baseline或读生产凭据。

### 证据归属：旧binary严格冻结，不给新版本带绿

- **112629 核心Local补全桌面PASS（仅归此binary）**：已读 `/workspace/verify-shots/completion-112629/results.log` 与 `chinese-path-quoted-draft.webp`。实际历史A重复去重+B、git默认候选不执行、`space 中文.txt`接受成带quote草稿且第二次明确提交才PUBLIC-A；public-a/folder仅inside/public-b仅only-b、cd只目录、空结果Enter/Tab不提交/范围外拒绝、两tab cwd/draft隔离、CtrlR/F smoke、#未配置和busy sleep时cat+Tab不提交均PASS。**SSH/SFTP/remote/approval未验**；仅normal app，父确认已关无PTY残留。其旧env-only描述与启动命令只归112629；不能给本settings binary带绿。
- **110421** 三项核心桌面PASS仅归 `commandbar-110421/` 的 `results.txt`、`19-ssh-output-exit1.webp`：Local粘贴→明确Enter中文exit0/按钮exit1、CtrlR只草稿、NL/#/agent未配置不执行、!!plan拒绝、busy阻止且保留draft/CtrlC130、history排除被阻命令、normal genericSSH乙🙂exit1与Local丙🙂exit0各自隔离。可选mock pending/cancel没做，不带绿；38233及app/PTY已清。
- **104950** entry/resize/保存不连接、masked cancel重开空、rejectpin→acceptremember、真实SSH-OK-104950/SSH-RECONNECTED和各settled viewport stty通过仅归 `entry-resize-104950/`。drag仍未验（origin未移动，不确证回归）；34777已退役。102103/103833历史/搜索验收继续只归各自binary。
- 五个旧binary/hash/mtime/manifest保持原值；旧HOME/log/dist无写入；无外部源码写入被发现。本次TestPlatform/headless不是桌面实拍PASS。

## 历史112629初交：已冻结真实命令栏补全（核心GUI后已回，以以上归档为准；旧env-only仅归该binary）

`dist/omnipanel-native-completion-20261113-112629`；SHA256 `35e701b5b960026879b5d92bbcfe2064501650493f366785d1e9006457e4d545`；mtime **2026-11-13 11:25:43.257801132 +08:00 (Asia/Shanghai)**；201614456 bytes。manifest `native-completion-artifact-20261113-112629.json`。

真实纵切：命令栏 **Tab打开**，当前会话已保存的Shell历史（既有SQL/index/fuzzy服务）与当前真实OSC cwd目录候选；路径场景抑制历史/模板，目录/文件按旧命令策略过滤、点文件规则、前缀/模糊评分、稳定去重和上限。↑↓环选，←→按页边界翻页，Shift+Tab前选，Tab/Enter/鼠标选择**仅填实际草稿**；Esc关闭保留字段焦点；Shift+Enter不触发候选接受/提交。空结果Enter/Tab不落Shell。接受时没有PTY write、stdout或历史记录，第二次明确提交才执行；按住Enter的重复事件也不能自动执行刚选草稿。

仅浮层打开才发起80ms延迟路径读取；tab+PTY generation+input+cursor+cwd+serial校验，取消/失焦/换tab隔离；已作废候选保留空浮层的no-submit屏障，避免“本想选候选”的Enter突然成为执行。CtrlR/CtrlF归既有history/find入口；浮层关闭时原↑↓历史浏览不变。Shell/AI/Plan三分类、未配置提示、busy/TUI/unknown和pending审批保护保留；AI/Plan输入不作Shell候选。SDK Root在raw capture前消费Tab，故使用**仅当前window真实命令字段**的pre-binding interceptor，配合同一事件raw-capture屏障，不能让↑↓又去browse_history；不拦截认证字段或直通PTY。
### 本批来源映射（只读官方0.8.58）

| 官方 | Native复用/迁移 |
|---|---|
| useCommandCompletion.ts：merge/high-first/30、80ms、seqRef、apply replacement | S/command_completion.rs；N/completion_ui.rs；跨provider同插入再去重，byte-safe范围 |
| providers/historyProvider.ts + useSessionCommandHistory / commandHistoryIndex / fuzzyMatch | 复用S/terminal_history.rs真实store/index/fuzzy；当前session Shell历史；整条历史替换整个草稿避免参数中嵌入整命令 |
| providers/pathProvider.ts：policy/resolve target/dotfile/rank/directory slash | 实际scoped read_dir，真实OSC cwd、quote-aware token及POSIX安全路径插入；SSH明确unsupported |
| providers/templateProvider.ts | 原固定defaults逐项迁移，无用户库/生产配置读取 |
| parseCommandLine / CommandInput picker keys / CommandBarPopover | 实际GPUI浮层和字段导航/选入；保留Focus、空结果和无执行屏障；非React portal/独立filter框全复制 |

**真实边界，不是全齐：** LocalFS只列显式 `OMNIPANEL_NATIVE_COMPLETION_ROOT` canonical范围内的当前请求目录（最多4096目录项→20路径，合并最多30候选），不递归、不读文件内容、控制字符名/符号链接省略，范围外fail closed；未设置root可见禁用，绝不退回生产HOME或仓库。`~`展开/环境变量/完整shell AST、目录缓存、旧浮层独立过滤框与fuzzy字符高亮、@workspace资源、AI历史与用户命令库未迁移；本批输入字段本身可实时筛选。**SSH/SFTP paths显式unsupported，不用LocalFS伪造远端结果**。旧 `templateProvider.ts` 实际只有固定常用命令和git/docker/npm/pnpm/yarn子命令，本批逐项移植这些官方默认值，不扫描PATH或读取任何生产/用户模板配置；不声称完整用户库。Rust Unicode标量/UTF8坐标和名称顺序不是JS UTF16/locale逐角等价。不是产品100%。
自动证据：生产NativeApp/SDK Input实际click/type→候选绘制→↑↓/ShiftTab/Tab/Enter/Esc/←→/mouse→实际draft；真实PTY/SQLite历史去重、输入过滤、空结果不执行、带空格中文名quote和cursor、实际cd换cwd、双真实Local tab延迟结果错投拒绝及generation拒绝；另有真实generated pinned SSH path unsupported与pending关闭补全。共享transport内容无关write-attempt计数证明接受不曾尝试写PTY（resize输出不冒充写入）；接受片段实际recv为空、history不增。exact completion还在明确第二次提交后cat真实中文文件验证quote可执行。完整串行core17/services106/native51 + build、六项exact binary checks均EXIT0；legacy top paste+Enter→q仍false，历史-only自检字段不代表全应用能力。这是TestPlatform/headless，不是桌面实拍。

日志：`dist/native-completion-work-20261113/final-{core,services,native,build}.log` 与 `exact-{completion,commandbar,search,history,sessions,legacy}.log`。flags：`CARGO_TARGET_DIR=target-rs199 CARGO_INCREMENTAL=0 RUSTFLAGS='-C debuginfo=0' cargo +stable … --offline -j1`，测试 `-- --test-threads=1`；仅新隔离HOME/TMPDIR/public目录、真实PTY和新生成高端口SSH。执行者未自启GUI、未发布、未改baseline/生产凭据/host22/Windows/cloud/系统IME。
### 已回桌面归档：严格只归旧 binary，不继承给新补全版

- **104950（父11:08 Asia/Shanghai归档）**：已读 `/workspace/verify-shots/entry-resize-104950/results.txt`、`generic-ssh-printf-and-stty.webp`。normal侧栏新建SSH、Ctrl+Shift+N、save不connect、masked cancel后重开空、reject pin再accept+remember、真实generic SSH `SSH-OK-104950` / `SSH-RECONNECTED` 通过。Local stty 初25 93 / max39 135 / restore25 93 / resize25 62 / 新PTY25 62，SSH初连与重连25 93，均对应settled viewport。**drag仍未验**：一次(760,35)→(830,90)，X11 origin仍(0,0)，宽1536→1200；不确证逻辑回归，不为它打断新功能。34777与app已清理。
- **110421（父11:22 Asia/Shanghai归档）三项核心PASS**：已读 `/workspace/verify-shots/commandbar-110421/results.txt`、`19-ssh-output-exit1.webp`。Local粘贴不提交→Enter中文stdout/exit0，按钮printf+false实际exit1；CtrlR仅草稿。普通NL/#/agent均未配置不执行，!!plan明确拒绝；busy PUBLIC标记被拦且draft保留，CtrlC真实130，history不含NL或被阻止命令。normal generic SSH本轮38233：SSH乙🙂 exit1与Local丙🙂 exit0，输出/历史各自隔离。**可选mock pending/cancel本轮没做，不能带绿**；模型仍未配置。两app/PTY/38233清理，密码日志脱敏。
- 102103历史、103833搜索已验结论继续仅归各自binary；103833 find/history聚焦时不能直接互切仍须Escape。本批不改这项低优先缺口。旧产物/hash/manifest/HOME/log不写入，新补全版GUI一律待父独立验。

## 历史110421初交（其后GUI已回，以上归档为准）：普通 commandBar

`dist/omnipanel-native-commandbar-20261113-110421`；SHA256 `e0b8dd3e9bc1acffe1d2bbb5bfb7ed6b491bcd5d2f57ea6898d6a26aeacd3a53`；mtime **2026-11-13 11:04:21.081608351 +08:00 (Asia/Shanghai)**，201071064 bytes。 core17/services103/native49、exact commandbar/search/history/sessions/legacy EXIT0，新桌面未启；104950GUI状态不升级。

完成：命令栏普通 Shell 经字段 Enter /「执行 Shell」明确提交到当前真实 Local/SSH PTY；实际 stdout / OSC 退出码 / 当前 tab 的命令历史关联。不再把所有输入送 AI。分类取自只读旧0.8.58 `CommandInput.submit` + `commandInputRouting.ts`：先处理明确 `#` / `/agent ` AI 前缀，再按原 CJK/引号/意图短语/英文规则分流，其余 Shell；原 known verbs 集合不是执行白名单，未列出的程序/函数/复合命令仍可走 Shell。AI/NL 未配置仍显示未发送/未执行，不静默mock。按钮随意图显示「执行 Shell」或「请求 AI」。

保护：仅已连接、可信空闲、无TUI/未知状态、无AI活动/待审批时可提交；阻止时保留草稿。不覆盖/拼接已有直通PTY草稿；不注入粘贴控制字节。粘贴、编辑、历史选择仅填草稿不执行；成功实际写入后才清命令栏/记历史。busy/TUI按键与Ctrl+C继续原始PTY。待审批不能靠命令栏绕过；取消不执行提案，之后新的明确Shell提交仍可用。

边界：沿用旧版启发式，不是语义Shell解析器/安全白名单，歧义NL/路径仍可能误判，请用`#`或`/agent `明确AI意图；不声称所有JS/Rust Unicode空白角落完全一致。`!!plan`工作流面板未迁移，会可见拒绝并保留草稿、不落Shell。无旧版`ssh …`自动打开配置截获、全局actionStore队列策略、auto-ls/navigation增强、完整block/output/exit持久化；当前历史仍命令/cwd-only，退出码来自当前tab真实OSC、不是伪造/完整历史checkpoint。未知/无集成SSH提示符请用直通；补全与Windows/PowerShell多行分支未迁移，CtrlR/CtrlF直接互切仍须Escape。现有设计/搜索/历史/SSH入口/尺寸修复保留。

### 本批来源映射（baseline只读0.8.58）

| 官方路径/行为 | Native迁移/复用 | 未声称迁移 |
|---|---|---|
| T/CommandInput.tsx:submit432-474，明确# /agent、plan、分类、onSend | S/commandbar.rs `commandbar_intent`；N/app.rs `submit_command_bar` | !!plan面板不迁移，不把它误送Shell |
| T/commandInputRouting.ts及原test | 原verb/intent集合、CJK/paired-quote剥除、interactive prompt排除、英文规则顺序移植；JS ASCII词边界显式保留 | 原规则本身是启发式，不是新造allowlist；Unicode空白角落未穷尽 |
| T/useTerminalTabDockPane.handleSendCommand；executeTerminalCommand用户source/requireApproval:false/per-tab sender | 当前active TabId、connected/trusted-idle/AI pending guards；用户明确Shell无需AI批准，但不能绕过已有待审批 | ssh命令自动截获、actionStore全局策略/队列、auto-ls未迁移 |
| hooks/useTerminal.sendCommand；T/formatPtyCommandInput；Rust write_terminal/ssh_write | POSIX UTF8+CR格式、已有真实SshLink Local/SSH；实际OSC输出/退出；写成功记当前历史 | Windows/PowerShell多行、完整TerminalBlock捕获/checkpoint未迁移 |

S/terminal_commandbar_checks.rs与新`--self-test-commandbar`共用生产writer，真实Local/pinned合成SSH输出/exit/history。N/app_input_regression.rs三项实际字段hit/input/cancel/双tab，旧全AI行为暂恢复时stdout空失败，修复后通过。源SHA与精确日志见`native-commandbar-artifact-20261113-110421.json`。

## 历史104950初交：真实入口/初连尺寸修复，不扩大功能完成结论

`dist/omnipanel-native-entry-resize-20261113-104950`；SHA256 `881c90fccb91b5c5d61f8afe39202e452bba67667ab7f7322249c7ca30472127`；mtime **2026-11-13 10:49:09.799157183 +08:00 (Asia/Shanghai)**，200850016 bytes（文件名为归档时刻）。 core17/services100/native46、exact search/history/sessions/legacy EXIT0；新桌面未启，manifest `native-entry-resize-artifact-20261113-104950.json`。

N/app.rs：`open_connection_settings`统一顶部＋/会话侧栏可见 **新建 SSH…**/Ctrl+Shift+N；root焦点支持断开空页，保存不dial、saved-row打开未连接tab、显式连接后认证不变。顶部＋中心点击旧版GPUI本来通过，未复现父桌面失败，不捏造CSD根因；新增非CSD可见入口并给＋固定可用hit面积。N/shell/chrome.rs只加selector；N/app_input_regression.rs真正hit/input回归不是call handler冒充click。

N/app.rs：`launch_session`仍先校验generation/cancel；`install_connected_link`在Ready前真实resize最新per-tab尺寸，VT同尺寸；失败关闭transport。修复100×28捕获尺寸与layout93×25竞态；负向禁用该resize stty仍28 100，修复后实际25 93→19 71/关闭拒写/重连通过。不改toolbar假匹配。titlebar.rs/window_layout.rs/search_ui.rs/history_ui.rs/selection/compact相关源未变。

### 已结束的父桌面验收：只归对应 binary（2026-11-13 Asia/Shanghai）

- **102103 历史 PASS**：真实三条命令；Ctrl+R 三条→`printf` 模糊两条；Enter 只填草稿不执行；↑↓恢复 DRAFT；未配置 NL 不入历史；第二 tab 一条独立删除不影响第一 tab 三条；重启第一 tab 三条保留；normal Local/test identity 隔离及进程端口清理通过。证据 `/workspace/verify-shots/history-102103/`（`normal-launch.log`、`normal-relaunch.log`、`test-launch.log`、`history-after-restart.webp`）。
- **102103 阻塞**：normal 顶部＋多次精确点击没开配置/无 tooltip，所以未保存合成 SSH 目标、尚未到认证/指纹；不能把 fixture 自己的连接按钮当 normal generic SSH PASS。`csd-printf-stty.webp` / `csd-titlebar-blank-drag.webp` 中真实 `stty size=28 100`、toolbar 为93×25。max/restore 通过，但这轮 resize 拖动无效。drag 起点 `(720,20)` 与图中 window top y20 重合，可能点中边框，**不据此确证 CSD 回归，也不声称拖动已过**。
- **103833 查找核心 PASS**：父 10:50 Asia/Shanghai 报告，已读 `/workspace/verify-shots/search-103833/find-output-count-1-of-2-highlight.webp` 和 `find-next-2-of-2-scrolled.webp`，`normal-launch.log` 同目录。拆分命令两处输出、50行间隔，1/2→Enter2/2 实际滚到第二，Shift+Enter 实际滚回1/2；查询不入 PTY，Escape 恢复终端；Ctrl+R 填草稿不执行；AI kind 查未配置1/1、shell 无；sleep30 时 Ctrl+F raw `^F` 不开栏、Ctrl+C exit130，正常关闭无残留，未启 SSH。
- **103833 小缺口保留**：find 聚焦时 Ctrl+R 不直接切历史，history 聚焦时 Ctrl+F 不直接切查找，须先 Escape；两个框未同时显示。依优先级本批不改搜索/历史源码。上述 PASS 不套给新104950的桌面，也不把 normal SSH/未验项带绿。

## 历史20261113-103833初交：可见终端/文档查找完整纵切（不是 100% 复刻）

本批在冻结 102103 命令历史纵切之上，按只读旧版 0.8.58 FeedSearchBar/模型/高亮/Mod+F 入口，交付当前可见文档查找：PTY 快照 + live 后缀 + 可见 AI/followup 文本；非空查询按 Unicode 标量出现次数计数、Enter/Shift+Enter wrap、Escape 回焦点、必要滚动与当前命中高亮；查询框聚焦时输入不进 PTY；与 Ctrl+R 历史严格分离。空查询仍按 unit 计数。kind 全部/shell/AI 与仅失败可筛。源与官方 SHA 见 `native-search-artifact-20261113-103833.json`。

**真实缺口：** 不隐藏未匹配 PTY 行；不搜索 alt-screen/TUI 临时网格且 busy 时不拦截 Ctrl+F；折叠 thinking / 未展开紧凑执行详情 / OSC 隐藏载荷不入默认 haystack；failedOnly 对原始 PTY 无结构化状态；非 UTF-16、非 1:1 TerminalBlock。完整输出/AI block 与布局恢复、命令栏完整 shell/NL 路由、补全/settings/tmux/SFTP/真实模型 registry 仍缺。新桌面待父验，不继承 102103 待验实拍，不称产品 100%。102103 binary 未覆盖。细节见[NATIVE-REAL-SESSIONS.md](NATIVE-REAL-SESSIONS.md)。

## 历史20261113-102103：历史先交完整纵切，当时终端查找仍缺

本批提取官方Rust `terminal_history.rs`和storage v22 schema，移植`useCommandHistoryBrowse.ts`/`commandHistoryIndex.ts`/`fuzzyMatch.ts`的安全命令子集，真实PTY提交/批准写后持久化到native-only `terminal-history.sqlite3`。N/history_ui.rs真实CtrlR焦点/查询列表/滚动/填入不执行/删除清空；commandbar上下保留草稿，per-tab隔离，首会话稳定ID跨启动复用；同连接其他历史会话须显式选择，不合并。原服务参数/SQL、旧frontend来源SHA见`native-history-artifact-20261113-102103.json`。仅终端内部SQL存储，不启用数据库模块，不读取生产配置或shell history。

新增明显的未连接页**连接 SSH…**/取消动作，保存仍不dial，真实GPUI点击可到认证。旧095755父实拍旧三阻塞通过但在连接入口处受阻；粘贴替换未证明，blank drag未过，不能被本批源代码/测试改写成已过。新artifact自动17/95/42+exact三项EXIT0、桌面全待验；详见[NATIVE-REAL-SESSIONS.md](NATIVE-REAL-SESSIONS.md)。

**未实现FeedSearchBar，不把历史模糊查询当终端查找。** 旧FeedSearchBar/模型/TerminalBlockFeed:1099–1157实读确认是可见blocks的command/output/cwd或AI线程/reasoning匹配，kind/failed filters、block-ID计数、Enter/ShiftEnter循环定位并实际scrollIntoView、Escape关闭。Native没有这些入口/输出匹配/定位/高亮；本批遵照允许先交一个可验证完整纵切，不造mock search。

## 历史095755窄项修复，不扩大parity结论

093712父实拍仅确认真实Local命令/信号/resize/tab隔离，并发现字段不可键入、Local误标SSH测试、AI未配置无可见提示三项失败。094311保留其自动17/88/38与exact检查证据，不套用093712 GUI。095755初交自动17/89/40及exact检查通过；父后续实拍三项旧阻塞通过，但SSH连接入口不可发现、未走认证/指纹，复制替换未证明，blank drag仍未过。当前history新artifact的桌面验收仍待完成。根因、源文件范围、正常/显式测试启动和最多三项父验见 [NATIVE-REAL-SESSIONS.md](NATIVE-REAL-SESSIONS.md)。

字段编辑使用真实SDK Input默认文本/clipboard/焦点/composition，不再全键down stop；Root和PTY入口对modal fail closed。配置save不自动dial，masked认证取消清空、clipboard copy/cut不导出secret；hostkey probe/pin/明确接受拒绝的安全路径未改。Local/SSH标题来自实际连接类型，test审计仅显式fixture模式。无模型的NL显示本地应用错误notice，不伪装模型回复/命令结果、不fallbackecho；busy/TUI键盘仍原始PTY。

仅上述窄项，并不补齐下表历史/补全/search/settings/分屏/monitor/pool/tmux/SFTP/fullShellAgent等缺口；数据库继续defer。

## 来源与范围

只读baseline绝对根`/workspace/omnipanel-docker-check/fixed`，`Cargo.toml:48`及`src-tauri/tauri.conf.json:4`均为**0.8.58**。未发现/未声称已取得0.8.59源码；未启动官方server（包括--version）。实读`/workspace/omnipanel-native-design-refs/user-terminal-actual.png`与`approved-terminal-design.jpg`，它们展示Windows本地terminal/真实模型/文件入口，不是本副本已迁移功能的证明。

下表缩写：C=`src-tauri/src/commands`，R=`crates`，T=`frontend/src/modules/terminal`，均相对只读baseline；N=`crates/omnipanel-native/src`，S=`crates/omnipanel-app-services/src`，相对可写独立副本。仅代码定义、预留快捷键与实际入口有区别；不凭UI文本臆造已成功功能。

本轮复用：官方`omnipanel-core/src/terminal` portable-pty原实现及shell资源，来源hash/适配详见`S/local_pty_core/ORIGIN.md`；继续复用已存在`omnipanel-ssh`认证/PTY/shell I/O，仅增加认证连接内pin校验；另原样提取官方OpenAI-compatible provider到`R/omnipanel-ai-core/src/openai_provider.rs`，没有配置或外部调用。没有数据库扩容或数据库迁移工作。

## 完整入口能力映射（截至本批源码核对）

| 能力 | 旧版原路径/证据 | 当前实现路径 | 实际状态 / 缺口 | 测试证据与边界 |
|---|---|---|---|---|
|真实本地PTY / 默认入口|C/terminal.rs:create_terminal；R/omnipanel-core/src/terminal/{mod,config}.rs|N/app.rs:run_gui/ensure_subscribed/connect；S/local_pty_core/；S/ssh_link.rs:spawn_local_pty|本批真路径：normal默认自动开当前平台shell；不是127.0.0.1 SSH；共用生产bootstrap验证无server/DB|real-session-check：实际bash、OSC133 Idle、实际cwd；新GUI未验|
|shell枚举/切shell/WSL/PowerShell/Fish/Zsh|C/terminal.rs:list_shells；R/omnipanel-core/src/terminal/mod.rs:detect_shell/list_available_shells|S/local_pty_core/原代码提取；N新建Local仅默认shell|后端枚举/多shell分支已复用；GUI shell选择与用户profile/alias加载未迁移；本轮Linux Bash实测|不称Windows/WSL/其它shell兼容已过|
|cwd/shell集成与命令边界|R/omnipanel-core/resources/shell-integration/{bash.sh,fish.fish,powershell.ps1}；T/shellAgent/|S/resources/native-shell-integration/；S/shell_run.rs|Bash正常模式安全启动：动态真实user/host/pwd PS1，暂不加载user rc/alias hooks，HISTFILE=/dev/null；补OSC7及原脚本缺失PS1 B marker；Unknown/busy/alt拒绝AI|live真实cwd、OSC133 idle/exit130；远端无OSC时显示未知，不伪造本地目录|
|PTY resize / Ctrl+C / close清理|C/terminal.rs:write/resize/close；R/omnipanel-core/src/terminal/mod.rs|S/ssh_link.rs；S/local_pty_core::Terminal.kill；N/drop_terminal_session|真local resize/signal/close；HUP本PTY前台/自身shell，限时fallback kill；已reaped PID不再signal|61×17实际stty、sleep→CtrlC exit130恢复、自己的background child停止；不杀其它bot|
|通用SSH目标元数据/连接类型|C/ssh.rs:ssh_connect_connection；R/omnipanel-ssh/src/connection_config.rs|S/connections.rs:{Local,Ssh,SshLoopback}；N添加SSH配置/保存项导航|本批真实host/port/user/auth类型配置；nativehome仅非秘密配置；保存不dial|隔离server动态端口通过同一生产路径；无用户targets/22调用|
|SSH密码/keyboard-interactive|R/omnipanel-ssh/src/lib.rs:authenticate_with_password|原omnipanel-ssh复用；S/session_transport.rs:ssh_config/connect_session；N masked认证框|密码及旧backend keyboard-interactive fallback保留；本批GUI密码输入只在内存，提交/取消清框|隔离server密码成功、错误密码/用户拒绝；真实keyboard-interactive/MFA交互未验|
|SSH私钥 / 加密口令|R/omnipanel-ssh/src/lib.rs:authenticate_private_key|S/session_transport.rs:inline_key/ssh_config；S/connect_verified_ssh|显式粘贴内存PEM+可选passphrase；不读文件/不auto扫描/不导入正式keyring；不持久化|临时生成Ed25519正向、错误有效key/畸形PEM/auto拒绝；加密PEM口令与GUI未验|
|主机key信任与变更|R/omnipanel-ssh/src/lib.rs:Client.check_server_key原baseline直接Ok(true)|本副本omnipanel-ssh::probe_host_key/connect_verified；S/connections.trust_host_key；N HostKeyPending|安全补齐而非复制旧缺陷：probe认证前拒绝，UI明确核对并记住；实际认证连接再次pin，变更拒绝且不覆盖|错误pin/覆盖变更拒绝、probe不自动persist；同endpoint实际轮换与公网兼容未验|
|凭据存储/SSH config导入/agent/私钥管理|C/ssh.rs:ssh_list_config_hosts/ssh_connect_config_host/ssh_*_key；R/omnipanel-ssh/src/openssh_config.rs|native没有正式导入/私钥文件入口|明确未迁移；不自动读取~/.ssh、~/.omnipd或keyring，凭据不落json/日志|仅合成测试凭据；不把“可填写”当完整凭据管理|
|取消连接/认证失败/断网/重连|T/terminalReconnect.ts；T/autoReconnectTerminalSsh.ts；terminalStore.bumpReconnect|S/session_transport.rs:connect_session/probe_key；N connect_cancel/generation/connect/disconnect/start_pump|本批15s连接/12s探测界限；主动取消、关闭、失败真实报错；manual重连重新认证；新旧tab/连接generation拒绝迟到结果|真实stalled握手取消<1s、同server重连、server shutdown抵达client；自动退避重连未迁移|
|连接池/remote tmux持久会话|C/ssh.rs:ssh_pool_* / ssh_tmux_*；R/omnipanel-ssh/src/tmux/|每tab独立真实transport，未接pool/tmux UI|未迁移pool监控、tmux attach/list/kill与断线后持久恢复，不冒充后台能力全开放|隔离会话不等于tmux持久化|
|代理/跳板/端口隧道|C/ssh.rs:ssh_create_tunnel/ssh_close_tunnel；background/ssh_pool.rs|N/S暂无这些表单或Native连接编排|未迁移；不自动启代理或外部转发|无真实代理/网络环境测试|
|tabs新建/切换/关闭/隔离|T/TerminalPanel.tsx；frontend/src/stores/terminalStore.ts|N/terminal_session.rs/workspace；N/app.rs open_terminal_tab/close_tab|Local真实自动新tab；SSH保存配置打开tab后显式连接；每tab VT/document/transport独立|live双Local环境隔离；旧161003/143829 GUI隔离保留，不当本新binary实拍|
|tab重命名/批量关闭/工作区转移/会话分组|T/TerminalPanel.tsx:tab menus/workspace transfer；T/TerminalSessionsWorkspaceView.tsx|N简单会话树/标题/保存SSH列表|部分：真实状态点计数/选中/折叠/限宽；通用分组编辑/拖动排序/rename context/批量/工作区转移未迁移|不创建假host或多远程连接填树|
|分屏/布局|frontend/src/stores/terminalDockLayoutStore.ts；frontend/src/hooks/useGlobalShortcuts.ts:454|N单stage+tabs|baseline分屏快捷键明确是预留“暂未实现dockview split”，不能说旧版shortcut已可用；通用dock布局存储/拖动未迁移|Native无分屏；baseline通用dock分屏细节尚无实机证据|
|VT/ANSI/alt/TUI|T/TerminalView.tsx；T/terminalOutputModel.ts|S/vt.rs alacritty；N/terminal_view.rs/terminal_document.rs|真VT浅色palette、基本ANSI字体、busy/TUI全stage、resize/reflow；非截图/WebView|旧GUI有top CtrlC/sleep恢复；q已知未解；高级ANSI/mouse-reporting/复杂TUI未穷尽|
|history scroll/连续文档|T/terminalOutputModel.ts；T/TerminalPaneView.tsx|N/terminal_document.rs/app bounded flow|PTY+AI读序流、独立scroll；断开可看历史、重连freeze completed lines；无37空行撑屏|旧161003 120行max2083；新transport/history组合GUI待验|
|复制/粘贴/UTF8/primary selection|T/TerminalView.tsx/TerminalPaneView.tsx|N/terminal_view.rs/app；S/paste.rs|保留真实clipboard、bracketed paste、多行不自动submit、CtrlShiftC无SIGINT|旧161003混合正反、143829 48bytes；新Local bracketed buffer清行、自检；大忙时超大paste吞吐未穷尽|
|PTY+AI跨类型选择/边拖|T/terminalOutputModel.ts/FeedSearchHighlightText.tsx|N/document_selection.rs/SelectionScope|真实paint/TextLayout读序选区，跳按钮与隐藏协议；统一timer+固定ScrollHandle bounds|164113真实menuGUI；跨块GUI属161003；stationary held-edge仅真实GPUI输入clock，桌面未验|
|终端搜索/feed搜索|T/FeedSearchBar.tsx/feedSearchModel.ts/feedSearchHighlight.ts；scrollTerminalBlockIntoView.ts；hooks/useGlobalShortcuts.ts + stores/shortcutsStore.ts（search-terminal Mod+F）|S/feed_search.rs、S/terminal_search_checks.rs；N/search_ui.rs、app.rs、terminal_view.rs、terminal_toolbar.rs|本批可验证纵切：当前可见 PTY/AI 文本真实匹配与出现次数、前后跳/wrap、关闭回焦点、必要滚动+高亮；查询不写 PTY；与 Ctrl+R 分离。空查询仍 unit 级。不隐藏未匹配 PTY 行；不搜 alt-screen/TUI；折叠/紧凑隐藏详情与 OSC 载荷排除；failedOnly 主要对有 exit 的 AI；Unicode 标量非 UTF-16；非 1:1 TerminalBlock|services100 含模型单测与隔离真实 PTY `--self-test-search`；native43 含真实 GPUI draw/input 计数/跳转/滚动/回焦点/不写 PTY，并保留历史/模态/NL；新桌面待父验，不称 100%|
|字号/字体/光标/scrollback/复制设置|T/TerminalView.tsx + useTerminal.ts；stores/settingsStore.ts；SettingsPanel.tsx + FontFamilySelect.tsx|N/settings_ui.rs + terminal_typography.rs + 动态VT/TextLayout/选区/viewport；S/terminal_settings.rs|真实正常UI family/旧sizes/line-height、native-only保存取消重置与重启；cursor/blink/scrollback 已由 143828 接到 VT/paint（copy 等仍未迁移）|114633 字体自动已过；143828 桌面光标/闪烁/回滚待父，非pixel-perfect/全settings|
|shell原生补全/Readline历史/CtrlR|R/omnipanel-core/src/terminal；T/TerminalView.tsx passthrough|真正Local PTY转发键；可信idle CtrlR另进N/history_ui.rs，busy/TUI CtrlR原始透传|shell补全未变；本批应用历史独立提供，不以shell history冒充；不读取.bash_history/profile|busy CtrlR/CtrlC真实PTY自动过；shell Tab/复杂组合桌面仍待验|
|命令栏补全/模版/路径provider|T/commandBar/useCommandCompletion.ts；providers/{pathProvider,historyProvider,templateProvider}.ts|S/command_completion.rs + N/completion_ui.rs，复用terminal_history|真实已保存Shell历史+scoped真实cwd路径+官方static defaults；SFTP/@资源/AI历史/用户库/cache/独立filter高亮仍缺|新binary GPUI/realPTY自动已过、独立桌面待父，不拿shell补全或旧GUI带绿|
|命令历史索引/搜索/持久化/恢复|C/terminal_history.rs；R/omnipanel-store/src/terminal_history.rs/storage.rs v22；T/commandBar/{useCommandHistoryBrowse,useSessionCommandHistory,commandHistoryIndex,fuzzyMatch}.ts；T/terminalHistoryRepo.ts/terminalHistorySync.ts|S/terminal_history.rs（原SQL提取+隔离存储适配）；N/history_ui.rs/app.rs/terminal_session.rs|本批真实命令-only纵切：可信idle已提交或批准PTY写后入库；native-only SQLite；CtrlR query/匹配列表滚动、命令栏↑↓草稿恢复、作用域删除/二次清空。默认会话稳定ID跨启动，额外tab独立且同连接历史需显式切换；不合并连接。不存输出/AI线程，不做完整block/PTY布局恢复或shell历史导入，设置/高亮仍缺|services95含原服务测试/真SQLite重开和真实双PTY；native42含实际Input/draw/query/focus/scroll/no-leak/两tab与批准取消；新桌面待父验，不冒充FeedSearch|
|直通Enter路由/可信prompt/busy保护|T/passthroughAi/decidePassthroughEnter.ts/enterGates.ts|S/ai/routing.rs/shell_run.rs；N/handle_terminal_input|保留已提取规则；Local新OSC133跟踪，未知远端prompt不会当idle猜测；未配置模型不fallback mock|normal live OSC idle；旧11/33与busy fixture证据；任意远端shell集成未部署/未验|
|命令栏完整命令/自然语言行为|T/commandInputRouting.ts；T/useTerminalTabDockPane.ts:handleSendCommand；executeTerminalCommand.ts|S/commandbar.rs；N/submit_command_bar/start_ai|110421已交普通Shell→当前Local/SSH真实PTY、原分类/#/agent、actual stdout/exit/history；busy/unknown/pending fail closed。SSH命令自动截获/完整actionStore与建议等仍缺|core17/services103/native49与exact新检查通过；新桌面待父验，非完整命令栏全功能|
|AI配置/模型列表/安全key存储|C/ai.rs/ai_chat.rs；C/ai_models.rs；T/aiModelsStore.ts|N/provider_ui.rs + S/ai/configured.rs；正常单compatible provider/手动model/timeout/masked memory-only key|非secret持久化/重启key空；不读生产keyring；完整registry/目录/secure store未迁移|真实GPUI字段/保存取消/清除/重启/不泄漏自动已过；新provider GUI待父；外部调用0|
|OpenAI-compatible真实provider复用|R/omnipanel-ai/src/providers/openai.rs|已提取OpenAiProvider接NativeApp/官方run_turn；受限client、UTF8跨chunk和错误脱敏修补|真实Authorization/model/messages/tools/SSE及错误/取消；单provider显式配置，无mock fallback|本轮合成loopback协议真实HTTP/GPUI已过；不是外部模型/智力/完整ShellAgent验收|
|Anthropic/Ollama/agent source/proxy|R/omnipanel-ai/src/providers/{anthropic,ollama,agent_source}/；C/ai.rs proxy|现有core仅IR/official orchestrator+OpenAI provider|其余provider适配/SDK/代理配置未迁移|未授权真实外部调用，不伪造模型选项|
|AI逐命令审批/取消/多步工具结果|T/shellAgent/loop.ts + inlineToolBridge.ts；R/orchestrator/internal.rs|真实provider注入已提取run_turn，原ApprovalSlot/PtyExecBridge/Native按钮|GPUI逐tool批准第一步实际PTY→tool_result HTTP→第二步取消；真实tab/generation/关闭守卫；完整frontend ShellAgent/并行tools仍缺|本轮合成本地协议自动已过，新GUI待父；旧fixture GUI仅归旧binary；SSH组合/外部模型未验|
|自动批准/隐私策略|T/terminalApprovalPolicy.ts/terminalApprovalSettings.ts|N安全菜单强制逐命令确认/disabled其它项|只支持安全强制确认；旧自动批准策略/隐私配置未复刻，不假设“隐私”按钮有效|不为凑相同界面降低保护|
|AI对话历史/上下文/语义总结/自动命名|T/TerminalAiThreadView.tsx/aiThreadBridge.ts/sessionAutoName.ts；T/ai/TerminalModuleContextBridge.tsx|N AiTimelineTurn+compact事实exit结果，简单请求标题|部分内联流/思考折叠/审批历史；真实语义总结/线程恢复/上下文收集/AI rename未实现|没有模型就不伪造总结/cargo通过；确定性结果不是模型总结|
|文件入口/SFTP/远程编辑/预览/拖放|C/ssh.rs:sftp_list/download/upload/mkdir/remove/rename/chmod；T/TerminalPaneView.tsx drop；T/TerminalFilePreviewSubWindow.tsx|旧ssh crate中已有底层SFTP；Native toolbar file明确disabled|底层Rust存在≠Native可用；终端入口文件/SFTP/编辑/拖放/预览均未迁移|本轮不访问真实文件服务器|
|目录面包屑/路径切换/链接|T/TerminalPathBreadcrumb.tsx/cwdPathListing.ts/terminalFileLinks.ts|Native仅真实OSC7 cwd显示/复制|目录浏览/同级切换/链接打开未迁移；误发DiskTree未纳入|不能把本机目录冒充远端|
|远端监控/进程/日志/媒体/归档|C/ssh.rs:ssh_pool_fetch_stats/process/log/archive/media；R/omnipanel-ssh/src/{stats,log_tail,media}.rs|Native相关入口disabled|未迁移，不伪造系统负载/隐私/远端数据；不是本批扩模块任务|底层库有代码不等于GUI功能可用|
|window/chrome/scale/min/footer|用户认可参考图与原版实拍；frontend原工作台|N/titlebar.rs/window_layout.rs/theme.rs/shell；本副本GPUI X11 hint补丁|保留已做好CSD窗口控件/800×576min/固定footer/蓝按钮/绿边compact结果/菜单|145842/152017/164113真实GUI分别归属；新binary须父窄回归，不继承全绿|
|平台/运行边界|R/omnipanel-core localShell平台分支；C/ssh.rs etc|当前本地Linux GPUI实现|q、HTTP并发偶发未解；IME/生产SSH/真实模型/真实Windows/Wayland未验|不能把这些兼容项当“设计已100%”理由|

## 本批安全/生命周期架构

- normal与显式test共用`session_transport::open_session_runtime`；normal只Local builtin，不启SSH测试server、不seed SQLite、不读生产配置。GUI默认Local真实自动连接；测试服务仅`OMNIPANEL_NATIVE_TEST_MODE=1`或显式headless测试入口启动。
- 统一真实transport handle（历史兼容名SshLink）内部为Local官方Terminal或原SshSession；VT/document/selection/AI桥仍用相同I/O接口，不造假输出或把Local绕回SSH。Local bounded输出队列；关闭先同步清自己的PTY再退出窗口。
- SSH保存只有目标/用户/auth类型/明确批准的公开hostkey pin。凭据仅masked GUI输入→一次内存config，提交/取消清输入；不保存、不打印，不读用户key文件/agent/keyring。PEM仅显式粘贴，可带内存passphrase；禁止keyPath=auto回落。
- 第一次probe在认证前拒绝key并取fingerprint；用户显式“记住指纹并连接”才persist；实际connect_verified再次核pin，防probe与连接间换key。已有pin变化直接拒绝，不自动覆盖。
- connect token、超时、per-tab generation保护断开/关闭/重连；已完成PTY行保留。手动重连可用但自动退避/MFA完整交互/tmux持久化仍缺。

## 按优先继续（不是用一轮mock图宣称全复刻）

P0：父验104950正常侧栏「新建 SSH…」完整合成SSH认证/指纹/拒绝重试链、实际stty同步与bounds中心CSD；103833查找核心已过但直接find/history跨快捷切换缺口先保留。补通用SSH GUI错误处理与平台兼容覆盖。
P1：官方 filter 隐藏未匹配 block、UTF-16 完全一致、alt-screen 内容查找仍缺；完整输出/AI blocks与会话布局恢复仍缺；普通commandbar Shell/NL已交；其余SSH命令截获/actionStore/完整block路由、远端/资源等剩余补全；cursor/blink/scrollback 的 VT/paint 已由 143828 迁入，copyOnSelect 已按官方默认关迁入（自动测试覆盖保存/取消/开关剪贴板；桌面验收另记）；单OpenAI-compatible真实配置/内存凭据/请求与逐tool已交；其余provider/secure store/完整registry仍缺；本轮仅本地协议，后续外部模型须另获用户明确授权。
P2：文件/SFTP/编辑预览、会话高级管理/工作区dock、SSH config/agent/跳板/隧道、tmux/自动重连；范围逐项确认，数据库继续defer。

## 交付与证据

当前查找纵切交付为`omnipanel-native-search-20261113-103833`；SHA256 `4736617008d099ebb6e7cabf40c827ae0ae3548fc3410b2b597aef7f380f28ee`；mtime **2026-11-13 10:38:08.871181598 +08:00 (Asia/Shanghai)**。core17/services100/native43及exact search/history/sessions/legacy EXIT0，未自己GUI；不继承102103待验实拍。冻结历史产物仍为`omnipanel-native-history-20261113-102103`（SHA256 `fa46c2596ae497c441124cadae89881e6b7ca3f574647465b039dfc280bf0e15`，mtime 2026-11-13 10:20:39.013574221 +08:00），未被覆盖。以下为094311历史归档，不是当前产物。

最终binary `/workspace/omnipanel-native-mvp/dist/omnipanel-native-real-sessions-20261113-094311`；SHA256 `518bade16faf65146bbc5a9439185b6167d37b3a6b32c45a3df9006593d37d80`；mtime 2026-11-13 09:43:11.583258907 +0800（Asia/Shanghai）。core17/services88/native38完整串行通过，精确binary real-sessions与legacy各EXIT0；日志/启动/最多5项GUI见[NATIVE-REAL-SESSIONS.md](NATIVE-REAL-SESSIONS.md)。新GUI未启动。自然断线释放transport并更新状态、旧generation异步结果拒绝写入。Bash安全启动暂不加载profile/alias、不写常规磁盘history，不能称profile/持久历史迁移完成。所有旧binary/hash/mtime保留；本执行者没有GUI自操/真实目标22/用户私钥/token/生产keyring/Windows/云/IME/发布操作。
