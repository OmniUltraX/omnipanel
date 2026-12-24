# 原生壳验收矩阵（目标，不是已全部通过）

「完全可用、对齐 Tauri 体验」是目标。每一项要区分：已实现 / 自动测试 / 桌面已验 / mock 或真实未验。未经过对应栏的项不得写成已通过。

基线：官方对照现为 **0.8.70**（只读树 `/workspace/omnipanel-official-v0.8.70`）。历史轮次仍以当时的 0.8.58 记录为准。IME、生产连接、真实云模型、本产物桌面 GUI 默认都是未验。

## 当前 20261122-150642：设置 Cancel/Escape 不写盘、不应用（Asia/Shanghai；新 GUI 待父，不继承 143828 Cancel 为 PASS）

产物 `dist/omnipanel-native-settings-cancel-20261122-150642`；SHA256 `ddce911fbd9c7ea3041ed1e403484cf87f69a230728a1f0c5a7eaaf917ee5227`；mtime **2026-11-22 15:06:42.142347722 +08:00 (Asia/Shanghai)**；203195664 bytes。

| 项 | 自动测试 | 桌面 GUI | 说明 |
|---|---|---|---|
| Cancel/Escape 丢弃草稿，不写 JSON，不改变已应用的光标/闪烁/回滚/字体 | 是（新 GPUI 回归，含已保存文件的内容+mtime 保持） | **UNVERIFIED** | 不继承 143828 Cancel FAIL 为通过；待父用本产物独立验收 |
| 明确「保存并应用」仍写盘并应用到活光标 | 是（同测试后续步骤） | **UNVERIFIED** | 143828 的保存通过不自动转给本产物 |
| 无设置文件时取消不创建 JSON | 是 | **UNVERIFIED** | 对应 143828 在空 HOME 上取消却写出文件的失败路径 |
| 页脚 重置/取消/保存 hit 框不重叠 | 是（debug_bounds） | **UNVERIFIED** | 减轻误点到保存的可能，不是外观重做 |
| 八项 exact CLI（隔离 HOME） | 全 EXIT 0 | 无 GUI | settings/completion/commandbar/search/history/provider/sessions/legacy |
| 套件 | native 56 | — | rustc 1.99.1，`--offline -j1`，测试 `--test-threads=1`；Cargo.lock 未改 |

**边界/剩余缺口：** 完整 ShellAgent/Plan、SFTP/远端补全、gpuAccel/autoLs/tmux/自动重连（copyOnSelect 与 historyPersist 已迁入，桌面验收另记）、多 provider/secure store、官方 SSH IdentityFile/vault、mesh 等非终端范围。非法 scrollback 2000 仍仅自动测试（芯片不可输入）。闪烁周期与「保存后计时重启」桌面仍未精确计时。本轮无外部模型/API、无生产配置、无用户 Windows、无自启 GUI。**不是 100%。**

## 历史 20261122-143828：官方 0.8.70 基线对照 + 光标样式/闪烁/回滚行数 + russh nodelay（Asia/Shanghai；独立 GUI mixed，Cancel FAIL）

只读基线 `/workspace/omnipanel-official-v0.8.70`，tag **v0.8.70**，commit `47655232c315c7fa18d63890e6f21bd725b651d6`，published 上海时间 **2026-11-22 02:52:34**。产物 `dist/omnipanel-native-cursor-scrollback-20261122-143828`；SHA256 `bbc18128bf3381fbeda02b342417e007fa2cfa360867fa923ae715424dac12ff`；mtime **2026-11-22 14:38:28.779109227 +08:00 (Asia/Shanghai)**；203185864 bytes。

父独立 GUI 证据 `/workspace/verify-shots/cursor-scrollback-143828/results.txt`：光标样式会真实变化（默认竖线）、闪烁开/关可见、回滚芯片默认 10000、明确保存与同隔离根重启恢复、普通 printf 与标题「本地终端」通过；**Cancel 明确 FAIL**（文案「保存才应用，取消不改」，但取消把草稿写入 JSON 并应用到活光标，关键截图 after-cancel-block-cursor.png、settings-after-cancel-reopen.webp、terminal-settings-after-cancel.json）。非法 2000 因只有芯片未桌面验证；闪烁周期目测约 1.9s，「保存后计时重启」未独立计时。状态栏间隔号仅记录。以上结论只归 143828，**不得继承到后续产物，尤其不得把 Cancel 写成已通过**。本轮未改该 binary/hash/mtime/manifest。

| 项 | 自动测试 | 桌面 GUI | 说明 |
|---|---|---|---|
| 设置 JSON 默认 bar / blink true / scrollback 10000；缺字段可加载 | 是（services + `--self-test-settings` 含 `cursor_style_blink_scrollback`） | 未验 | deny_unknown_fields；非法 2000 拒绝且不写盘 |
| 主屏 VT `set_history_limit` 真实裁剪 | 是（vt 单测 + GPUI `seq 1..1200` cap 1000 驱逐 SB0001、保留 SB1200） | 未验 | alt-screen 不另给历史；冻结 TerminalDocument 块不回溯驱逐 |
| 光标块/竖线/下划线绘制与 500ms 半周期闪烁、保存重启计时 | 是（GPUI TestPlatform 偏好应用） | **UNVERIFIED** | 桌面观感/1s 周期待父；不重做已验收终端外观 |
| russh nodelay true | 是（ssh 单测对照默认 false） | 不适用 | 本轮无真实 SSH 主机/22 端口 |
| 八项 exact CLI（隔离 HOME） | 全 EXIT 0 | 无 GUI | 含 settings/completion/commandbar/search/history/provider/sessions/legacy |
| 套件 | core 17 / services 113 / ssh 152 / native 55 | — | `--offline -j1`，测试 `--test-threads=1`；Cargo.lock 未改 |

**边界/剩余缺口：** 完整 ShellAgent/Plan、SFTP/远端补全、gpuAccel/autoLs/tmux/自动重连（copyOnSelect 与 historyPersist 已迁入，桌面验收另记）、多 provider/secure store、官方 SSH IdentityFile/vault（禁止读生产密钥）、mesh 等非终端范围。本轮无外部模型/API、无生产 `~/.omnipd`/keyring、无用户 Windows、无自启 GUI。**不是 100%。** 新 binary 独立桌面 GUI 待父。历史 114633 三项 GUI 结论不继承到本产物。

## 历史 20261113-122450：真实OpenAI-compatible配置 / 流式请求 / 逐tool批准（Asia/Shanghai；新GUI待父）

`dist/omnipanel-native-provider-20261113-122450`；SHA256 `71672a2b92061a8ef82158974925c964f07ec7d6343fb7c5486d4abb15495e09`；mtime **2026-11-13 12:22:01.357231759 +08:00 (Asia/Shanghai)**；203079928 bytes。manifest `native-provider-artifact-20261113-122450.json`。

| 范围 | 自动证据 | 独立桌面/缺口 |
|---|---|---|
| 正常配置/内存key | 真实GPUI菜单字段、masked复制保护、取消/清除/保存/重启；无自动HTTP/PTY/history/SQLite/log key泄漏 | 本provider binary GUI待父 |
| 真实OpenAI-compatible协议 | 官方提取client实际HTTP headers/model/messages/tools，跨UTF8分片SSE思考/文本/tool args | 仅本轮127合成协议；外部模型调用0，不是智力PASS |
| 原编排/逐tool批准/真实PTY | 实际UI批准第一步→真实OSC输出→后续HTTP tool_result；第二步实际取消，一次PTY输入/两次HTTP | 非完整ShellAgent/Plan/并行tools；本版GUI待父 |
| 错误与隔离 | 实际401/断流/超时与匿名端口状态误判回归、双tab迟到/真实disconnect generation/关闭未批准 | 长流/压力/其他providers未验 |
| 固定产物/回归 | core17/services110/native54/build + 最终八exact EXIT0；旧六manifest/binary不变，中间121451保留弃用 | 114633仅partial、112629仅Local核心，均不继承 |

**边界/剩余缺口：** 仅单OpenAI-compatible配置与串行 `omni_terminal_exec` 真实纵切；没有迁完官方多provider/model registry、Anthropic/Ollama/ACP/agent-source、自动模型目录/appendV1/代理策略、secure store或完整frontend ShellAgent/observing/autocontinue/agent-session/Plan。并行交错多tool delta、长流/高并发压力未验，不保证所有兼容厂商逐角一致。PTY捕获仍是OSC133完成的有界真实输出，未完成/取消/超时不伪造成功。cursor/blink/scrollback 的 VT/paint 已由 143828 迁入（桌面未验）；远端SFTP补全等旧缺口仍在。**本轮外部模型/provider API调用为0，真实AI智力与生产连接完全未验**；无真实凭据/host22/Windows/系统IME/官方debug服务/发布。不是100%，新binary独立桌面GUI待父。

### 独立旧GUI归属（不继承给当前provider binary）

- **114633 settings桌面partial/core通过**：已读 `/workspace/verify-shots/settings-114633/acceptance-summary.log`。合法字体/字号/行高/root保存及同HOME重启恢复；stty实际观测**13 62**，日志62cols；字号999/不存在root拒绝、修改取消不生效；无env scope空禁用→正常UI启用真实中文空格路径草稿；public-b重启仅only-b、public-a越界无候选；CtrlR历史8条不执行/CtrlF匹配、正常stdout及AI未配置、reset仅草稿取消且history保留通过。**精确选区命中、settings字段不泄漏PTY、scope in-flight旧异步结果拒绝三项独立GUI仍UNVERIFIED**；SSH本轮未测，before/after frames未打包，不能称桌面字形精确校准全过。app已关，normal/restart-launch日志保留。自动GPUI证据不能填这三项桌面空白。
- **112629** 核心Local补全桌面PASS仅归 `completion-112629/results.log` 与 `chinese-path-quoted-draft.webp`：历史去重/git默认候选/quoted中文空格草稿与二次明确提交、实际cwd/目录/空结果/越界/双tab、CtrlR/F/#未配置/busy保护通过；SSH/SFTP/remote/approval未验。
- **110421** 三项核心PASS仅归原commandbar binary；可选mock pending/cancel未做。**104950** entry/SSH/stty通过仅归原binary，drag仍未验。所有旧artifact/hash/mtime/manifest/HOME/log不改；34777/38233等旧端点退役，不重用作本轮服务。

## 历史114633初交：已冻结settings纵切（其后GUI partial/core已回，以上归档为准）

`dist/omnipanel-native-settings-20261113-114633`；SHA256 `91ec376012a66bd62d2c120dc8927265849783e39901715f2e162a1e829f8aaf`；mtime **2026-11-13 11:45:08.178707886 +08:00 (Asia/Shanghai)**；201897152 bytes。manifest `native-settings-artifact-20261113-114633.json`。

| 范围 | 自动证据 | 桌面/缺口 |
|---|---|---|
| 正常settings UI/非secret持久化 | 实际菜单/字段、Tab/Enter/Escape、非法拒绝、取消/重置草稿、保存/restart，PTY input write不增 | 本版独立桌面待父 |
| 字体/行高实际生效 | 真Cosmic已安装字体/形状font-id/advance/TextLayout、新选区命中、实际PTY stty19 73 | 不是Noop指标或只改toolbar；桌面视觉/SSH字体resize待验 |
| 无env的真实scope | 正常UI禁用→A启用→B，cwd范围与真实文件候选、晚到A拒绝、restart；env非法/空不回落 | SSH/SFTP unsupported，不读文件内容，不扫描生产目录 |
| 回归/固定artifact | core17/services108/native52/build、七项exact EXIT0；旧五binary/manifest/hash/mtime不变 | 本settings版GUI待父；不继承112629/104950/110421 |

**仍未齐，不称全settings/100%：** （114633 当时记录）cursor style/blink、scrollback上限其后由 143828 接到 VT/paint；copy-on-select、paste/auto-ls/主题/ligature等其他旧终端设置仍未接UI；完整SFTP、路径缓存/~展开/独立filter/fuzzy高亮/@资源/AI历史/用户模板库仍缺。官方useTerminal当前只在初始化读取字体，本native有意提供受测的即时应用adapter，不声称官方已有同样live订阅。新binary桌面字体观感/小窗/SSH字体resize仍待独立GUI；Windows/系统IME/真实云/生产连接未验。没有自启GUI、发布、修改官方baseline或读生产凭据。

### 证据归属：旧binary严格冻结，不给新版本带绿

- **112629 核心Local补全桌面PASS（仅归此binary）**：已读 `/workspace/verify-shots/completion-112629/results.log` 与 `chinese-path-quoted-draft.webp`。实际历史A重复去重+B、git默认候选不执行、`space 中文.txt`接受成带quote草稿且第二次明确提交才PUBLIC-A；public-a/folder仅inside/public-b仅only-b、cd只目录、空结果Enter/Tab不提交/范围外拒绝、两tab cwd/draft隔离、CtrlR/F smoke、#未配置和busy sleep时cat+Tab不提交均PASS。**SSH/SFTP/remote/approval未验**；仅normal app，父确认已关无PTY残留。其旧env-only描述与启动命令只归112629；不能给本settings binary带绿。
- **110421** 三项核心桌面PASS仅归 `commandbar-110421/` 的 `results.txt`、`19-ssh-output-exit1.webp`：Local粘贴→明确Enter中文exit0/按钮exit1、CtrlR只草稿、NL/#/agent未配置不执行、!!plan拒绝、busy阻止且保留draft/CtrlC130、history排除被阻命令、normal genericSSH乙🙂exit1与Local丙🙂exit0各自隔离。可选mock pending/cancel没做，不带绿；38233及app/PTY已清。
- **104950** entry/resize/保存不连接、masked cancel重开空、rejectpin→acceptremember、真实SSH-OK-104950/SSH-RECONNECTED和各settled viewport stty通过仅归 `entry-resize-104950/`。drag仍未验（origin未移动，不确证回归）；34777已退役。102103/103833历史/搜索验收继续只归各自binary。
- 五个旧binary/hash/mtime/manifest保持原值；旧HOME/log/dist无写入；无外部源码写入被发现。本次TestPlatform/headless不是桌面实拍PASS。

## 历史112629初交：已冻结真实命令栏补全（核心GUI后已回，以以上归档为准；旧env-only仅归该binary）

`dist/omnipanel-native-completion-20261113-112629`；SHA256 `35e701b5b960026879b5d92bbcfe2064501650493f366785d1e9006457e4d545`；mtime **2026-11-13 11:25:43.257801132 +08:00 (Asia/Shanghai)**；201614456 bytes。manifest `native-completion-artifact-20261113-112629.json`。

| 范围 | 自动证据 | 桌面/缺口 |
|---|---|---|
| 已保存历史/真实cwd路径 | SQL持久历史去重；实际目录、空格中文quote、实际cd与空结果 | 新binary待验；Local仅显式范围；SSH/SFTP unsupported |
| 真实字段和选择 | GPUI Input→paint→↑↓/ShiftTab/Tab/Enter/Esc/左右分页/鼠标→draft；PTY write-attempt不增，recv/history不增；held Enter保护 | 非桌面PASS；旧独立filter框/fuzzy高亮/缓存/@资源/AI历史/用户库未齐 |
| 生命周期/保护 | 双真实tab+generation+context+serial错投拒绝；真实SSH禁用LocalFS；pending/模态/unknown/TUI与route/history/search全套保留 | CtrlR/CtrlF历史与搜索之间直接切换仍须Escape；真实云/Windows/IME未验 |
| 产物 | core17/services106/native51串行/build与六项exact EXIT0；旧binary/hash/mtime/manifest保留 | 新补全版独立GUI待父；不得继承104950/110421 |

### 已回桌面归档：严格只归旧 binary，不继承给新补全版

- **104950（父11:08 Asia/Shanghai归档）**：已读 `/workspace/verify-shots/entry-resize-104950/results.txt`、`generic-ssh-printf-and-stty.webp`。normal侧栏新建SSH、Ctrl+Shift+N、save不connect、masked cancel后重开空、reject pin再accept+remember、真实generic SSH `SSH-OK-104950` / `SSH-RECONNECTED` 通过。Local stty 初25 93 / max39 135 / restore25 93 / resize25 62 / 新PTY25 62，SSH初连与重连25 93，均对应settled viewport。**drag仍未验**：一次(760,35)→(830,90)，X11 origin仍(0,0)，宽1536→1200；不确证逻辑回归，不为它打断新功能。34777与app已清理。
- **110421（父11:22 Asia/Shanghai归档）三项核心PASS**：已读 `/workspace/verify-shots/commandbar-110421/results.txt`、`19-ssh-output-exit1.webp`。Local粘贴不提交→Enter中文stdout/exit0，按钮printf+false实际exit1；CtrlR仅草稿。普通NL/#/agent均未配置不执行，!!plan明确拒绝；busy PUBLIC标记被拦且draft保留，CtrlC真实130，history不含NL或被阻止命令。normal generic SSH本轮38233：SSH乙🙂 exit1与Local丙🙂 exit0，输出/历史各自隔离。**可选mock pending/cancel本轮没做，不能带绿**；模型仍未配置。两app/PTY/38233清理，密码日志脱敏。
- 102103历史、103833搜索已验结论继续仅归各自binary；103833 find/history聚焦时不能直接互切仍须Escape。本批不改这项低优先缺口。旧产物/hash/manifest/HOME/log不写入，新补全版GUI一律待父独立验。

## 历史110421初交（其后GUI已回，以上归档为准）：真实外部命令栏

| 范围 | 自动真实证据 | 桌面 / 仍缺 |
|---|---|---|
| Shell字段→提交→当前PTY | 实际NativeApp Input点击/键入/粘贴→Enter与按钮；Local UTF8 stdout/OSC exit0与1、每会话历史；pinned生成高端口SSH真实UTF8/exit1与另一Local无交叉写入 | 新110421桌面待验，不套104950；不是旧版完整block/actionStore策略 |
| 旧版提交意图 | 官方CommandInput / commandInputRouting / formatPtyCommandInput实读；#、/agent优先AI，原启发式顺序，未列出程序照样Shell；自检用共享生产writer | 非语义安全分类器；!!plan可见未迁移、不执行；Unicode空白边缘等价未穷尽 |
| 保护 | 粘贴不写PTY/不记历史；NL未配置可见no-send/no-exec；unknown/TUI保留草稿、sleep/CtrlC真实130；待审批字段Enter不绕过、实际cancel不执行、新Shell之后可用 | 未集成SSH未知prompt不允许commandbar提交，需直通；不把待审批blocked误称通过执行 |
| 保留与产物 | core17/services103/native49串行/build、exact commandbar/search/history/sessions/legacy EXIT0；冻结旧dist元数据；CSD/search/history/selection/compact源未变 | completion/full checkpoints/Windows/cloud/IME仍缺；历史与搜索已验状态只归102103/103833，104950GUI未升级；top paste+Enter/q仍false |

`dist/omnipanel-native-commandbar-20261113-110421`；SHA256 `e0b8dd3e9bc1acffe1d2bbb5bfb7ed6b491bcd5d2f57ea6898d6a26aeacd3a53`；mtime **2026-11-13 11:04:21.081608351 +08:00 (Asia/Shanghai)**，201071064 bytes。 manifest `native-commandbar-artifact-20261113-110421.json`。来源/启动/最多3项GUI见[NATIVE-REAL-SESSIONS.md](NATIVE-REAL-SESSIONS.md)。

## 历史104950初交：先修正常入口与实际尺寸（Asia/Shanghai）

| 范围 | 自动实测 | 桌面状态 / 真实缺口 |
|---|---|---|
| 正常会话可见新建入口 | actual NativeApp 鼠标命中新建 SSH…→字段输入/保存button→saved-row两次click不重复tab→显式连接button→masked认证取消清空；断开页Ctrl+Shift+N真实事件回归 | 顶部＋旧版中心click在GPUI可打开，桌面失效未复现；新入口及完整normal generic SSH密码/指纹链须父验，不拿fixture按钮带绿 |
| transport初次resize | 生产generation校验后的installer，用真实100×28 Bash PTY同步93×25，stty25 93；第二resize19 71；关闭拒写及新PTY重连；禁用完成resize实际28 100失败 | 新binary实际桌面toolbar/stty同步待验；不伪造尺寸文本 |
| CSD / 既有能力 | titlebar/window_layout/search/history/selection/controls未变；native46保留真实GPUI历史/搜索/模态/NL | 只读核对drag zone，旧y20起点可能边框；无CSD修复或新桌面拖动PASS声明 |
| 产物 | core17/services100/native46串行 + build，exact search/history/sessions/legacy EXIT0 | 104950新桌面待验；旧top paste+Enter/q仍false；直接find/history跨快捷切换缺口未改 |

`dist/omnipanel-native-entry-resize-20261113-104950`；SHA256 `881c90fccb91b5c5d61f8afe39202e452bba67667ab7f7322249c7ca30472127`；mtime **2026-11-13 10:49:09.799157183 +08:00 (Asia/Shanghai)**，200850016 bytes（文件名为归档时刻）。 manifest `native-entry-resize-artifact-20261113-104950.json`。仅3源文件变化，旧产物保留。

### 已结束的父桌面验收：只归对应 binary（2026-11-13 Asia/Shanghai）

- **102103 历史 PASS**：真实三条命令；Ctrl+R 三条→`printf` 模糊两条；Enter 只填草稿不执行；↑↓恢复 DRAFT；未配置 NL 不入历史；第二 tab 一条独立删除不影响第一 tab 三条；重启第一 tab 三条保留；normal Local/test identity 隔离及进程端口清理通过。证据 `/workspace/verify-shots/history-102103/`（`normal-launch.log`、`normal-relaunch.log`、`test-launch.log`、`history-after-restart.webp`）。
- **102103 阻塞**：normal 顶部＋多次精确点击没开配置/无 tooltip，所以未保存合成 SSH 目标、尚未到认证/指纹；不能把 fixture 自己的连接按钮当 normal generic SSH PASS。`csd-printf-stty.webp` / `csd-titlebar-blank-drag.webp` 中真实 `stty size=28 100`、toolbar 为93×25。max/restore 通过，但这轮 resize 拖动无效。drag 起点 `(720,20)` 与图中 window top y20 重合，可能点中边框，**不据此确证 CSD 回归，也不声称拖动已过**。
- **103833 查找核心 PASS**：父 10:50 Asia/Shanghai 报告，已读 `/workspace/verify-shots/search-103833/find-output-count-1-of-2-highlight.webp` 和 `find-next-2-of-2-scrolled.webp`，`normal-launch.log` 同目录。拆分命令两处输出、50行间隔，1/2→Enter2/2 实际滚到第二，Shift+Enter 实际滚回1/2；查询不入 PTY，Escape 恢复终端；Ctrl+R 填草稿不执行；AI kind 查未配置1/1、shell 无；sleep30 时 Ctrl+F raw `^F` 不开栏、Ctrl+C exit130，正常关闭无残留，未启 SSH。
- **103833 小缺口保留**：find 聚焦时 Ctrl+R 不直接切历史，history 聚焦时 Ctrl+F 不直接切查找，须先 Escape；两个框未同时显示。依优先级本批不改搜索/历史源码。上述 PASS 不套给新104950的桌面，也不把 normal SSH/未验项带绿。

## 历史20261113-103833初交（后续桌面结果见上）：可见终端/文档查找完整纵切（Asia/Shanghai）

| 范围 | 新artifact自动证据 | 桌面/未实现边界 |
|---|---|---|
| 当前可见内容查找 | 旧 FeedSearchBar/模型/高亮实读后移植；真实隔离 PTY 可见文本出现次数、kind 过滤、隐藏 capture 不匹配、可见未配置 notice 可查；`--self-test-search` EXIT0 | 不是 1:1 TerminalBlock；不隐藏未匹配 PTY 行；Unicode 标量而非 UTF-16 |
| Ctrl+F / 前后跳 / 关闭焦点 / 滚动 | 实际 NativeApp/SDK Input draw：打开查找、粘贴查询不写 PTY、两处远隔命中计数、Enter/Shift+Enter wrap、必要滚动、Escape 回终端焦点；与 Ctrl+R 互斥 | 新桌面待父验；不继承 102103 待验实拍 |
| alt-screen/TUI 与隐藏详情 | busy/TUI 时 Ctrl+F 不打开查找且保持 raw；Ctrl+C 仍到真实 PTY；紧凑/折叠/OSC 载荷默认不入 haystack | 不搜索临时全屏 TUI 网格；failedOnly 对原始 PTY 无结构化状态 |
| 既有能力保留 | 同一套 GPUI 回归仍覆盖历史/模态剪贴板/未配置提示与 Local 标题/busy raw | 命令历史、连接 SSH…、CSD/min/选区/compact 须父窄回归，不报已全部桌面通过 |
| 产物/保护 | core17/services100/native43 串行；exact search/history/sessions/legacy 各 EXIT0；theme/terminal_document 与 102103 字节一致；其余原保护文件仅 rustfmt 导入/换行，terminal_view 另加命中高亮 | `omnipanel-native-search-20261113-103833`；102103 未覆盖；top paste+Enter/q 仍 false；不报 100% |

102103 历史产物冻结未改。细节、hash/mtime、独立 HOME 启动和至多三项父查找脚本见[NATIVE-REAL-SESSIONS.md](NATIVE-REAL-SESSIONS.md)。

## 历史20261113-102103：命令历史完整纵切 + 明确SSH连接动作（Asia/Shanghai）

| 范围 | 新artifact自动证据 | 桌面/未实现边界 |
|---|---|---|
| 真实应用命令历史 | 旧Rust SQL服务/schema提取，实际PTY提交后入库，文件重开/新App实例保留，per-session load/retention/delete/clear | Normal仅native root新`terminal-history.sqlite3`；不是数据库模块；完整输出/AI blocks/PTY布局恢复未迁移 |
| Ctrl+R/命令栏↑↓ | 实际NativeApp/SDK Input draw/type/不同query粘贴、焦点隔离、真实匹配列表导航/滚动、草稿恢复/光标末尾编辑、选择仅填入不执行 | 查询的是命令历史，不是终端FeedSearch；所有新桌面行为待验 |
| 隔离/安全 | 两真实LocalPTY/独立tab命令与草稿，scoped delete/confirmed clear；auth/PEM/NL未配置/未批准/cancel不入库；busy CtrlR raw/CtrlC通过 | 仅已提交命令，payload空；不导入shell dotfiles；通用秘密检测有限，literal shell secrets不要输入 |
| SSH可发现入口 | 未连接页可见连接/取消，真实GPUI按钮click进入masked认证；重复open-or-focus不新建tab；real isolated SSH后端自检通过 | 095755父GUI在未连接入口处阻塞，故密码/指纹链未验；新整链仍须桌面验 |
| 产物/保护 | core17/services95/native42串行；新exact history/sessions/legacy各EXIT0；CSD/layout/controls/document/selection文件未变 | `omnipanel-native-history-20261113-102103`；top paste+Enter/q仍false；终端搜索本批明确未实现，不报100% |

095755父于2026-11-13 10:15 Asia/Shanghai报告：双模式未配置提示/Local身份/字段键入Tab/保存不连接实际通过；粘贴同值不足证明替换；保存项到认证入口不可发现，密码/指纹未到；max/restore/resize/CtrlC通过，blank drag未移动仍未过。其证据`/workspace/verify-shots/ui-blockers-095755/`归095755，不能套给本新artifact。细节、hash/mtime、独立HOME启动和至多四项父验见[NATIVE-REAL-SESSIONS.md](NATIVE-REAL-SESSIONS.md)。

## 历史095755：三项真实GUI阻塞修复（最新父实拍状态见当前节）（Asia/Shanghai）

| 范围 | 自动证据 | 桌面边界 |
|---|---|---|
| SSH字段键入/粘贴/焦点 | 实际NativeApp+SDK Root/Input，mouse click后键入/Tab/CtrlV/marked text、masked copy/cut、Escape清空；save只metadata、不建session；real PTY无字段内容 | 093712实拍失败；新095755 GUI待父验，不用单元测试冒充 |
| Local/SSH身份 | 不再硬编码SSH测试；实际Local NL请求draw后title本地终端；真实SSH配置tab有SSH前缀；fixture audit需显式test mode | 093712错误标签是已知失败，094311未实拍；新GUI待验 |
| 未配置模型反馈 | 同步 per-turn notice实际draw且在viewport，双模式显示未发送/未执行；无proposal/mock；真实PTY未执行NL；busy CtrlC raw仍抵达真实PTY | 093712只有裸文本失败；新GUI待验；真实provider仍未配置/未迁移完整 |
| 回归/产物 | core17/services89/native40串行，新exact sessions/legacy EXIT0；before-fix真实字段测试失败日志保留 | top paste+Enter/q仍false；新artifact不是100%复刻 |
| 设计/安全 | CSD/window_layout/controls/document/selection源hash未变；只独立副本/临时HOME/自有SSH高端口合成认证 | 无自行GUI、生产凭据/host22、外部AI/系统IME/Windows/发布 |

binary/hash/mtime、证据及最多三项父验见 [NATIVE-REAL-SESSIONS.md](NATIVE-REAL-SESSIONS.md)。

## 历史094311真实会话首批：2026-11-13（Asia/Shanghai）

| 项目 | 当前证据 | 状态边界 |
|---|---|---|
| 默认真实本地 PTY / 不自动夹具 | open_normal 不启 SSH server、不 seed SQLite；实际 bash 输入/OSC133/OSC7 cwd/两tab env/resize/中断/重连；安全启动不加载用户rc、不写常规history | 自动实测通过；新 GUI 待父验 |
| 通用 SSH auth/hostkey | 复用原 SSH 服务；高端口自建server + 合成 password/PEM；错误user/password/PEM/pin拒绝、公开pin存储不覆盖、stalled probe取消、server outage失败不fallback | 真实传输测试通过；未用用户host/22/真实key；GUI指纹弹层待验 |
| 默认 AI | 无key仍未配置；正常单OpenAI-compatible配置与显式真实client请求已接，key仅内存；mock只显式且无fallback | 完整registry/其他providers未齐；本轮仅合成本地协议，不能称外部云模型已过 |
| 构建/回归 | 完整core17/services88/native38串行；094311独立binary + exact真实会话/legacy各EXIT0 | 完整自动回归≠桌面成功；094311未GUI；旧093712首次HOME失败日志与重试保留 |
| 设计保护 | titlebar/window_layout/controls/document_selection/document与164113源hash一致 | 新binary不继承旧GUI验收 |
| 旧版完整功能 | 源码逐项映射见 TERMINAL-FEATURE-PARITY.md | history/补全/search/settings/分屏/monitor/pool/tmux/SFTP/fullShellAgent仍缺，数据库defer |

产物、hash/mtime、正常/显式测试启动及最多5项 GUI 检查见 [NATIVE-REAL-SESSIONS.md](NATIVE-REAL-SESSIONS.md)。无正式环境/Windows/发布/外部AI/系统IME操作。以下按旧产物保留历史，不把“视觉实现”当“功能复刻”。

## 历史164113窄收尾 / 161003真实GUI归档

| 范围 | 真实证据 | 边界 |
|---|---|---|
| 164113菜单键选可见性 | 生产Theme::update设置SDK实际accent，不叠hover；真实GPUI popup持有focus，指针移走后Down/Down/Up蓝quad移动、Enter正确action；hover同色；Escape/外点/disabled/实际测试clipboard过 | **164113真实GUI已过**：pointer移走DownDownUpDown高亮移动、Enter切命令栏；PTY prompt不变，无submit/AI；hover/key同色，Escape/外点close；宿主Root fallback零键证据仍保留 |
| 164113真实cwd复制 | 更多Copy选区disabled，Down两次/Enter→commandbar仅paste `/home/box`，真实匹配toolbar；9chars/9bytes，随后清空 | 无submit；不是执行cd，也不代表目录浏览功能 |
| 164113本次窗口/关闭 | canonical1024×576/scale1.5/actualClient/status_in_client=true；appfixture正常关闭disconnect_requested=true | 无pending，本次cancel_ai/close_unapproved_slot=false；不冒充pending close或其它窗口功能复测 |
| 164113持续边拖 | 修复前实绘viewport y0→-14.5错误；修后ScrollHandle固定bounds；生产共享30ms scheduler，实际mouse down+一次pressed move，六tick -14.30→-85.80逐次变化、无需后续move | 不是手设offset/公式，也不是桌面按住静止证据 |
| mouseup / tab取消 | mouseup后task=None/300ms零tick；测试宿主F6保持left pressed切session后旧-114.40/新0均稳定 | F6只是测试宿主输入，不是产品新快捷键；未实例化全SSH NativeApp |
| 161003 canonical/default、prompt/toolbar/footer | `canonical-connected.webp` / `default-fit-maximized.webp`真实fit无第二系统框、动态彩色PS1 | 字体/spacing仍未pixel-perfect；此次min只log，真实拖动证据属152017 |
| 161003双tab/模式/审批/精确输入 | 最终11chars33bytes exact=true，FIRST真实输出exit0→SECOND独立取消；模式粘贴不自动提交/approval阻切换 | 初期部分10字误拷不算正确，不伪造每次尝试都成功 |
| 161003混合选择 | forward/reverse-paste实拍，含请求/思考/命令/PTY/结果、不含按钮，命令栏paste未执行 | 不含隐藏协议详情；新binaryGUI不直接继承 |
| 161003真长历史 | 120行max_y2083 overflowtrue；固定footer同屏 | computer drag立即mouseup，持续held-edge桌面未验 |
| 161003 busy / close | raw Ctrl+L为^L没清屏，Ctrl+C exit130恢复；pending custom X两tab三安全旗标全true/无native残留 | raw键不是toolbar Clear disabled验证；q未解决 |
| 164113检查 | native38（含真实GPUI输入paint）、服务85串行、生产build；exact新binary selftest EXIT0；仅三源文件变化，旧161003hash/mtime完整 | q/并发HTTP偶发未解；真实云/IME/生产未验另列，不说100% |

binary `/workspace/omnipanel-native-mvp/dist/omnipanel-native-menu-edge-164113`；SHA256 `c0cf0a604d1f0f8d22bcfb4b98dbe48e5b1cf23b6f6cb525f1897392f24360f8`；mtime **2026-11-12 16:41:13.736858647 +0800 (Asia/Shanghai)**；198640136 bytes。161003及所有旧产物未覆盖。

启动与已执行GUI脚本归档见`TERMINAL-DESIGN-CONVERGENCE.md`最上节；本次真实证据`/workspace/verify-shots/menu-edge-164113/{mode-keyboard-second-selected.webp,cwd-commandbar-paste.webp,terminal-menu-outside-closed.webp,launch.log}`。2026-11-12 16:50（Asia/Shanghai）仅更新这3份文档，无新code/GUI/build；所有binary/artifact元数据不改。桌面持续dragscroll未验，不重验其它binary通过项；字体/spacing/基线设计校准与q/HTTP/IME/云等运行兼容边界分列，不称100%。161003实拍根目录`/workspace/verify-shots/terminal-complete-161003/`。无自行桌面/生产/Windows/发布/DiskTree/新Page。

## 161003初交历史矩阵（当时待验，随后真实结论以上节为准）

| 终端设计目标 | 实现/自动证据 | 本候选真实桌面 |
|---|---|---|
| 原生图标toolbar/mode/model/操作菜单 | 生产Root/PopupMenu真实draw、mouse、方向/Enter、Escape/外点、disabled与512/736/976pane bounds通过；mode/本地模型状态有真实handler，复制/粘贴/清屏/到底、cwd复制有实际作用 | **待父验**，不把SDK测试当实拍 |
| rail/tree/footer真实密度 | terminal可用、其它迁移项disabled；实时session数/PTY/AI/mode/input计数；UTF8实际codec、locale未报告就未知；无假时间/统计/多host | **待父验** |
| shell动态彩色prompt | shell PS1实际\u@\h/\w + reset；OSC7 HOSTNAME/PWD、OSC133 A/B精准PS1 capture；34列/碎片/半截echo仍完整11字门闩测试；真实fixture链通过 | **待父验**prompt观感/输入 |
| 主流PTY+AI统一选区 | 实际TextLayout/PTY paint geometry、Unicode边界/正反copy/顺序/跳按钮；native真实鼠标draw回归过，辅助协议区不入主流 | **待父验**实际剪贴板/中文 |
| 真正视窗外持续拖滚 | 30ms timer改真实ScrollHandle、stationary edge多tick、mouseup停止在实际GPUI输入测试通过；生产tab/foreground/lost-button取消门闩 | **待父验**长历史非短内容滚轮 |
| 字体/spacing/ANSI | 12px mono/17px、24px蓝主/绿approval/浅蓝思考/compact结果保留；bold/italic/underline/strike真实paint与列宽/reset测试过；高级underline近似/字体基线未称像素一致 | **待新实拍** |
| titlebar/min/compact保护 | protected source hash核对旧产物；原GPUI渲染回归继续过；152017真实min与145842窗口/结果证据仍只归旧binary | 新binary窄回归待父验，不继承全绿 |
| 当前自动检查 | native38、services85串行/build通过；精确binary隔离selftest **EXIT0**，见`terminal-complete-artifact-161003.json`及`terminal-complete-161003-self-test.log` | 不是视觉通过 |
| 真实remaining | 协议披露不入主流混选/高级VT装饰/极大历史/复杂TUI未穷尽；字体像素核准待实拍；未迁移模块disabled。q/HTTP并发偶发另列；云/IME/生产未验不是这些设计差距的借口 | 不报产品100% |

binary `/workspace/omnipanel-native-mvp/dist/omnipanel-native-terminal-complete-161003`；SHA256 `18853c5c778580c2dfb463ff99f0c30d6b6c860d8349edc176eb8920b5b30b69`；mtime **2026-11-12 16:10:03.951772083 +0800 (Asia/Shanghai)**。本轮最多5项父GUI脚本/启动见设计文档顶节；没有自己GUI/新Page/发布/生产/Windows/真实AI操作。152017旧hash/mtime保留。

## 152017历史矩阵：min边界与Client标题栏主项真实通过

| 项目 | 精确binary / 证据结论 |
|---|---|
| effective minimum | **152017真实WM通过**：1200×864 device /1.5 =800×576 logical；initial1536×864→1024×576，角拖1290×864→860×576，再小释放clamp1200×864→800×576；稳定、title/footer在屏内 |
| 底边 / 右边逐边probe | 在800×576处越界释放后图与layout log不变；**分别释放后的独立xwininfo未保存**，不补造测量，不声称每条边有独立WM数值 |
| Client / pending close | **152017真实通过**：actualClient无第二系统框；精确FIRST pending未批准，custom X三安全标志全true，父确认无native残留 |
| 精确输入边界 | 第二次clipboard完整句+LF为12/34，Enter route/accepted为11/33 exact=true→FIRST；第一10字OTHER尝试未批准关闭。**本轮没有FIRST批准/SECOND GUI链** |
| 自定义窗口全部操作 / compact结果 | **145842真实GUI已过**drag/max按钮/双击max-restore/min→任务栏restore/角resize/close；FIRST真实output/exit0、compact行/details收展、SECOND取消。不是152017本轮全部重测 |
| 两模式 / 两tab / 纯PTY跨块选择 / reflow | 原143829实拍按该binary保留；48/48仅paste、99→31→99 END保留，不扩大为AI正文混合选择或152017本轮复测 |
| 长历史固定底栏 | 140519有120行真实overflow证据；此次152017短内容不是新增长历史验收 |
| 明确设计未完成项 | 工具条完整icon/menu、安全/模型配置菜单/文件入口；完整活动栏与通用多级分组管理；参考绿色用户主机+蓝cwd真实PS1；PTY+AI卡统一选区/视窗外自动拖滚；字体属性、图标/徽标/footer快捷元素与逐项字重/基线校准未齐 |
| 独立运行/兼容性边界 | 云模型/IME/生产SSH未验；真实语义总结未实现、只显示确定性exit/输出；q粘贴后退出、HTTP并发偶发、极大历史/复杂TUI等另列，不能混作设计差距借口或全部100% |
| 本次动作范围 | **只改README/本矩阵/设计文档**；无code/build/GUI/Page/打包/正式Windows/云；binary/hash/mtime不变 |

证据 `/workspace/verify-shots/minimum-152017/{pending-first-exact.webp,actualsizes.log,run.log}`。binary `/workspace/omnipanel-native-mvp/dist/omnipanel-native-minimum-152017`；SHA256 `05174d99f40f5e8467cd0876d5869ce793b2688a84258824fc7e9dc8c8a0f3f1`；mtime **2026-11-12 15:20:17.804732597 +0800（Asia/Shanghai）**。最终启动与完整“设计已实现/未实现/兼容性未验”分列在设计文档顶节。

## 145842初交历史矩阵（当时min失败，已于152017实机通过）

| 项目 | binary与真实状态 |
|---|---|
| 双模式精确11字/33bytes→FIRST真实output/exit0→SECOND单独取消 | **143829 GUI通过**，tab-1/RequestId(1)、tab-2/RequestId(2)；input清空/pending Enter不重发、两个tab历史独立 |
| 蓝24px主按钮、绿边、浅蓝思考、等宽code、重复交互无panic | **143829实拍通过**，见hover-fix-143829代表图/app.log；没有继续改这些稳定机制 |
| 纯PTY跨块COPY-A/B拖选复制→commandbar仅paste | **143829 GUI通过48chars/48bytes**；换行栏内显示空格；不是AI正文混合选择 |
| WIDE长行reflow与恢复footer | **143829 GUI99→31→99，END保留不混prompt，恢复client1025×576/statusinclient=true**；不是长历史滚动证据 |
| 紧凑蓝结果/执行详情 | **145842实现与真实GPUI draw通过，新GUI待验**；默认24px内容行、完整已存capture/reply按需展开180px滚动、收起无空白；保留PTY/审批历史，不伪造语义summary |
| 自定义标题栏/控件/拖动/resize/close安全 | **145842真实GPUI组件draw/action-dispatch通过，实际WM GUI待验**；请求Client、identity/header/tabs一体30px，34×30控件，不拖动冒泡；close未批准slot；GPUI TestWindow minimize/zoom未实现，不能当WM通过 |
| Linux decoration限制 | X11需compositor与GTK frame extents；Wayland协商可拒绝。Server fallback真实标明且不画重复controls；若仍系统外框即未完成自定义标题栏 |
| 新合并产物底栏/CSD边角/最小尺寸/restore几何 | **新GUI待验**，不套用旧binary的status证据；Root按CSD inner surface约束，不用OS viewport撑高 |
| 回归与旧产物 | native34/services83串行/build；exact隔离selftest EXIT0；143829/142335/140519/round15 hash/mtime均未动。新产物没有自己GUI |
| 具体remaining | 新结果视觉/详情、实际WM所有操作、合并后纯PTY复制reflow GUI；混合AI selection/自动拖滚、q、IME、真模型、HTTP偶发照旧。不称100% |

新文件 `/workspace/omnipanel-native-mvp/dist/omnipanel-native-result-titlebar-145842`；SHA256 `4b9fdb1d49e2b45665cc65cc25039a8aea04e2fed3d03a16b11dc49bad6fe085`；mtime **2026-11-12 14:58:42.925481053 +0800 (Asia/Shanghai)**。启动/最小脚本/所有既有证据路径见设计收敛文档顶节。新产物只涉及结果与标题栏，不扩其他模块。

## 143829初交归档：随后上述窄项GUI已通过

| 项目 | 真实证据与结论 |
|---|---|
| 142335精确直通输入→FIRST | GUI日志11字/33bytes、三个stage exact=true、同一public hex，tab-1/RequestId(1)，FIRST；**已证实路由，不是两步GUI通过** |
| 142335 FIRST Pending渲染 | **失败**：div.rs:867 `hover style already set`；FIRST未批准，SECOND未到，external未测；蓝/绿无渲染后图 |
| 确定重复style根因 | 实例hover占槽与组件button.rs:751第二次hover冲突；旧组合真实GPUI Window::draw复现同panic (`terminal-hover-before-draw.log`) |
| 单点修复 | 只去实例hover closure；CustomVariant保留蓝normal/hover/active，组件独占注册；正确tokens、24px hit/3px/12px、绿边均保留，未禁交互 |
| Pending/Executed/Cancelled/Disabled | **实际GPUI无桌面draw回归通过**；NativeApp共用卡片renderer与真实Button，hover/press/release/focus/raw Enter/Space、disabled零触发、实际hit24px；不是纯model测试，也不是桌面验收 |
| 新143829组件集成/蓝绿视觉/双模式剪贴板链 | **随后真实GUI窄项通过，见最上节**；初交时的待验声明已由该binary实拍更新 |
| 自动检查 | native30、services83串行、生产feature build通过；精确binary隔离selftest EXIT0见log；不把数字当产品完成 |
| 既有geometry/滚动证据 | 142335 canonical1024×576 status_in_client=true；140519已实滚120行/非底端底栏完整；不当作143829新实拍 |
| 其余缺口 | q/IME/真实模型/混合AI选择拖选/reflow桌面覆盖/并发HTTP偶发照旧；误发DiskTree未实施 |

独立文件 `/workspace/omnipanel-native-mvp/dist/omnipanel-native-hover-fix-143829`；SHA256 `563ec9ff317f300fec5a7c3b09c6f30264f4d637bd95055369233eeff4153507`；mtime **2026-11-12 14:38:29.276053870 +0800 (Asia/Shanghai)**。`terminal-hover-artifact.json`；旧142335/140519/round15 hash/mtime均未变。没有自己GUI、prod、Windows或发布操作。

## 140519真实GUI / 142335旧归档（142335实际崩溃以上节为准）

140519：主按钮/Send黑色、tiny pill与淡绿边 **失败**。canonical1024×576@1.5、120行真实滚动max_y1765、非底端input/send/status完整；default1264×728 status_in_client=true **定向通过**。crossblock/tab/reflow/q此次未测。原输入报告不能称11字精确通过：截图为命令栏、旧日志无chars/exact记录，只见单步echo；字节变化阶段未知，不能贸然说matcher回归或仅复制错误。

修复 `omnipanel-native-blue-input-142335` / SHA256 `6f978a3000d7fc39be95f88e3c1cb48924fdf277a0d0874fad3aba25d7132ed9` / mtime 2026-11-12 14:23:35.850516420 +0800（Asia/Shanghai）：真实Theme tokens/legacy漂移根因已回归复现，改Theme::update；真正按钮显式24px/3px/12px与蓝色实例样式，绿边加深。请求输入逐stage public-only hex审计、成功提交后清空与pending防重复；matcher文件摘要未变。相同文件第一行在interactive/external的独立真实PTY两步链自动验证，**该binary随后FIRST卡构造panic，GUI颜色/命中/两模式链未验**，不称100%。详见设计收敛文档最上节；不重启全量GUI。

## 140519原实现矩阵（历史计划；实拍更正以上节为准）

对应 `omnipanel-native-terminal-design-140519`，SHA256 `871c3c87ce052f4f29fbbff54c90af2491527502ccf98c3e87537e4b9268005f`，mtime 2026-11-12 14:05:19.468594296 +0800（Asia/Shanghai）。误发 DiskTree 要求未纳入。

| 项目 | 实现/自动检查 | 本 binary GUI状态 |
| --- | --- | --- |
| 认可设计的活动栏、真实层级/计数/状态、tabs/toolbar/footer、蓝主按钮/淡蓝思考/绿审批/代码chip | 已实现；27 native测试通过但不证明像素一致 | **待实拍**；不能沿用round15旧图 |
| 具体等宽字体、CJK cell、组合字符、颜色、软/硬换行历史reflow | 已实现并有模型回归 | **待实拍**；复杂Unicode/IME未验 |
| 蓝色结果块 | 实际session+request匹配的PTY capture exit/output，不是自然语言成功占位 | **待实拍** |
| 跨PTY块选择、正反向复制、tab独立、Ctrl+Shift+C不发送SIGINT | 已实现模型回归；不包含AI卡正文或拖选自动滚动 | **待实拍** |
| 非空长历史滚动 + bottom chrome固定 | 原有client绝对定位保留，新增max/offset/overflow日志 | **未验证**；必须真实120行、max_y>0并非底端同屏看底栏 |
| 11字/逐步批准→真实FIRST→SECOND独立确认取消/tab隔离 | services83串行及exact binary selftest保留 | 本binary **待定向复核**，round15证据不扩大 |
| q/忙碌保护 | 增强前台原样键路由；补实际CR；clean-top q=true，中文paste+Enter后q=false，Ctrl+C恢复；selftest标签不再声称q通过 | **q仍未解决**；busy保护门闩没有删除 |
| cwd/model/status来源 | 会话OSC7真实PWD或未知；只读禁用路径；只显示实际本地模拟项/真实shell与行列/退出码 | 待实拍；非真实模型/生产远端兼容证明 |
| P0/100%设计/IME/云 | 没有相应证据 | **否/未验**；并发HTTP偶发仍未解决 |

精确launcher、canonical client1024×576@1.5与GUI脚本见 `docs/TERMINAL-DESIGN-CONVERGENCE.md`。

## 第十五轮定向桌面归档结论（2026-11-12，Asia/Shanghai）

仅对应 `dist/omnipanel-native-round15-130519`，SHA256 `03980998499a1709c81b733baea4caca893cd289d6b451da368148a8d6a8d067`，mtime 2026-11-12 13:05:19.142251902 +0800（Asia/Shanghai）。父已看实拍；不是用自动测试代替GUI。旧矩阵各轮保留历史结论，本节限定当前更新范围。

| 对应项 | 本次真实GUI结论 | 证据/边界 |
| --- | --- | --- |
| S4/底栏布局 | 定向通过：1280×800、scale1.5，Windowed client1264×728；输入框、发送、status完整可见无裁切，status_in_client=true | `round15/window-fit-footer-after-scroll.webp`、`external-commandbar-footer-after-scroll.webp`、`launch.log`（均位于 `/workspace/verify-shots/`） |
| T4/T7/A3 直通多步 | 定向通过：精确11字Enter→FIRST提案→批准后真实history含FIRST→SECOND独立待确认→取消未写PTY，无SECOND执行 | `/workspace/verify-shots/round15/first-result-second-proposal-pending.webp`、`second-cancelled-no-pty-write.webp`。中文Enter进AI是预期，非失败 |
| 输入/取消呈现 | 本次未观察旧中文黑选区、双光标、取消卡旧承诺措辞 | 不等于所有选择/渲染情形全验 |
| 长历史滚动与固定底栏 | **未验证** | 滚轮时底栏可见，但内容未超viewport，不能判真正长历史滚动通过；截图名after-scroll不扩证据 |
| 已知缺口 | top q未解；真实模型/IME未测；跨block复制、窄窗历史reflow限制；并发HTTP捕获空事件偶发未解决 | 不沿用headless q通过为GUI q通过；P0仍否 |

详情见 `docs/ROUND15.md`。本次只更新已有文档，不新增实现、构建、GUI工作、打包、发布，不改binary及正式环境。

2026-11-12 用户 t31u 看过第八轮截图后明确批评「连玩具都不算，太拉了」。验收方向回到原 t26/t27：对齐官方 Tauri 可日用终端 / 数据 / AI，而不是夹具测试面板。呈现差距（确认区占终端、连接表单裸露、mock 文案堆积、Tab/工具条层级差）优先于继续刷单测。第九轮 `round9-workbench-chrome`（`dist/omnipanel-native-round9-102623`，mtime 10:26:23.748）做了可见壳层收敛，但 **10:30–10:33 桌面视觉未通过**（截图 `/workspace/verify-shots/round9/`）：字像 8–10px（根因是 GPUI scale 1.0 画在 1.5× 屏上，对话框约 240 逻辑 px）、字段无标签、AI 卡仍堆调试文案；Ctrl+Shift+V /「粘贴」未填入，命令栏 Enter 未提交。不得写成已达产品体验。第十轮 `round10-readable-shell`（`dist/omnipanel-native-round10-104056`，mtime 10:40:56.380）桌面 **部分通过**（约 10:44–10:46 +0800，截图 `/workspace/verify-shots/round10/`）：显式 scale 1.5 可读，400px 标签对话框与 AI 卡结构清楚，直通粘贴能插入完整 11 字中文且无 U+2060，命令栏粘贴/Enter 两步与 `echo ROUND10_PTY_OK` 通过。**未过：** 自动 scale 探测未生效（首次 1.0）；直通粘贴中文后 Enter 被 bash 执行（`command not found`），未进 AI；`07` 卡下终端看起来空白（未在截图中看见第一条 echo，判断为顶置卡挡住主缓冲顶部几行）。不得把自动测试绿写成桌面全过。第十一轮 `round11-paste-enter-route`（`dist/omnipanel-native-round11-105742`，mtime 10:57:42.656，SHA256 `b7a79aa0fc1dc69f1dd1622c76b5abfe3e3a34c11dea7ebbc20efc3b171dc870`）已修直通粘贴+Enter 路由、launcher 保留 1.5、卡改到底部；活夹具 paste+Enter 与隔离 `--self-test`（10:58:15，`terminal-paste-enter-routes-ai-ok`）已过。**该新 binary 的 GUI 尚未复验**，不得把第十轮部分通过或自检写成桌面已过。8b 粘贴自动测已过、GUI 未验，记录仍属于 `dist/omnipanel-native-round8b-101904`。不能标完全可用。

| ID | 目标 | 本轮实现 | 自动测试 | 桌面 | 备注 |
| --- | --- | --- | --- | --- | --- |
| S1 | 共用壳：导航、连接树、多 tab、工具栏、状态栏可复用 | 第四轮切片 | 部分（tab/状态纯函数） | 4b 00:32:42 通过（壳/多 tab 冒烟含在复验中） | 勿把 4b 结论套到更新 mtime |
| S2 | 多终端 tab 独立会话，切换不串输出，关闭断开清理 | 第四轮切片 | 是（门面多 SSH） | 4b 00:32:42 通过（同意只在 tab-2 执行，另一 tab 未串台） | 仅本地夹具 |
| S3 | 连接树分组/选择；本地测试连接可命名并隔离持久化 | 第四轮切片；4b 按连接单独显示未连接 | 是（添加不登录、拒绝非夹具端口） | **4b 00:32:42 通过**：夹具已连接而 127.0.0.1:22 未连接；同 ID 再添加被拒绝属正确去重 | 仅 loopback，不存密码，不连 22 |
| S4 | 原生 shell 呈现接近官方 workbench：活动栏、连接侧栏、紧凑 tabs、终端工具条、状态栏；添加连接非常驻裸表单；AI 确认紧凑且不挤占大半终端 | 第九轮：56/260/44/32/28 布局收敛；添加对话框；状态栏集中「本地夹具 · 非真实连接 · 基线 0.8.58」；终端优先，AI 浮卡 max 200px 可滚动；命令/目标/同意/取消/高危二次确认仍在。详见 `docs/ROUND9.md` 对照表 | 否（呈现以视觉为准；原 PTY/批准/粘贴 self-test 在 102623 上 EXIT 0，不能代替截图） | **第九轮 10:26:23 视觉未通过**（`/workspace/verify-shots/round9/`，不是项目内路径）。不得写成产品体验。**第十轮 10:40:56 部分通过**：显式 1.5 后字号与 400px 标签对话框、AI 卡结构清楚（02、07）；自动探测未过；07 卡下终端空白见 ROUND10。结论只属于该 binary | 不是 0.8.59。仍缺官方完整模块轨、主机搜索/右键、分屏拖拽、markdown 时间线、卡片内编辑命令 |
| T1 | echo / 大小写 / q / Ctrl+C / resize / stty | 前几轮已有 | 是 | 第一、二轮已验；第四轮 GUI 未验 | 回归 |
| T2 | 颜色 / 滚动 / 选区 / Ctrl+Shift+C | 第三轮 | 是 | 23:23 binary 已通过（`verify-shots/round3/`）；新 mtime binary 需重验 | IME 仍未测 |
| T3 | 直通 / 命令栏切换（官方 ID） | 第四轮入口；第五轮补工作状态条 | 是（模式与路由） | 第五轮 01:53:42：两模式待确认/取消/重试已过；**5b 02:27:28 定向通过**（思考/流式/待确认已截图，verify-shots/round5b/） | 名称不得改叫；5b 未重跑 SQL，不得写成全量验收 |
| T4 | 直通智能 Enter：NL 入环，命令/TUI 直通 | 5b：OSC 133 + 保守 Unknown/Busy 不自动 AI；可信提示符后才路由；本机 top 不靠 1049。第七轮去掉 `--norc`，live 钩子可加载 | 是（含真实夹具 sleep/top 与 live 退出码） | 第五轮 01:53:42 关键失败。**5b 02:27:28 定向通过**。**第六轮 02:59:01 定向通过**（09/10/11：sleep/top 中文 Enter 不进 AI，Ctrl+C 后恢复） | 不得把第五轮写全绿；**第七轮 04:25:01 定向通过** sleep/top 中文 Enter 保护（13–16），不得套用到更新 mtime；直通完整 AI 执行/回传链路在 04:25:01 未测。**第八轮 09:48:49.491 桌面部分通过，但直通完整 AI 链路仍未验**（粘贴失败，见 T8/ROUND8）。sleep 期间空粘贴+Enter **不得** 当作 busy 保护通过。不要禁用全部 interactive。**第十轮 10:40:56 直通粘贴后 Enter 失败**（04-direct-enter-shell-failure.webp：中文被 bash 当命令），不是 busy 门闩回退。**第十一轮 10:57:42 桌面部分通过**：空闲直通中文 Enter 进 AI 已过；sleep 粘贴 Enter 不进 AI 且 Ctrl+C 恢复已过；**失败是 top 粘贴后 Ctrl+C / `q` 退不出**（不是 1049 残留：05a 有 `Unknown command` 证明粘贴已送达，08 中 PID 132639 仍在跑）。第十二轮（11:15:01）修焦点与控制键送达，活夹具 top+`q`/Ctrl+C self-test 已过，**GUI 未验**；见 T8 / ROUND11 / ROUND12 |
| T5 | 命令栏自然语言走内联 AI 入口 | 入口+未配置/mock；4b 按 echo 提案 | mock 已测（echo 提案/取消不写/同意只写当前夹具） | **4b 00:32:42 通过**：预览 echo MOCK-ROUND4 并标明当前夹具 tab-2，始终本地 mock | 真实云未验 |
| T6 | 命令预览「同意并执行」/拒绝/取消；高风险二次确认 | 协议+状态机；预览写明夹具会话。第七轮增加无破坏入口 `echo MOCK-HIGH-RISK-REVIEW`；`rm -rf` 仍拒绝执行 | 是（含高危 review 不是 rm） | 4b / 5b 已在各自 mtime 过取消与只写当前 tab。**第六轮 02:59:01**：取消不执行、批准只原 tab、另 tab 隔离已过；高危 `rm -rf /` 只见到确认+取消，**不能称高危全验收**（08） | 不要在 GUI 跑 `rm -rf`。**第七轮 04:25:01 定向通过**（该 mtime）。**第八轮 09:48:49.491 定向通过**无破坏入口二次确认（11/12），结论只属于该 binary |
| T7 | 流式增量、停止取消、失败重试、会话隔离 | 第七轮成功路径为有界真实 PTY tool_result。第八轮：IR 与 HTTP 夹具在扫描全部 User 意图后可提议第二条（`echo MOCK-ROUND8-SECOND`），每步单独确认，取消不写 | 是（self-test：official-multi-step-second-proposal-ok official-multi-step-cancel-no-write-ok；另有 live 门面单测） | **第七轮 04:25:01 部分通过**（第二条提案失败）。**第八轮 09:48:49.491 命令栏多步部分通过**（verify-shots/round8/ 18–22）：复制完整中文「请连续执行两条夹具命令」，第一步真实输出，第二步 `echo MOCK-ROUND8-SECOND` 单独待确认，取消不执行，再逐步批准且只写所属 tab，第二条 exit 0，另 tab 隔离。**直通完整链路未验**（粘贴失败，23）。不得写全绿 | 文档触发不是 FIXTURE-SECOND-TOOL。运行中关终端 tab 未宣称。SQL / 无 mock 见 D1、A1 |
| D1 | 表树/分页/只读 SQL/错误/取消/上限 | 第五轮：查询改为后台可取消（progress_handler / native_slow），默认 30s 超时；关 tab 不回写 | 是（self-test：query-cancel-ok query-timeout-ok query-close-tab-no-writeback-ok） | 第五轮 01:53:42 已过（该 mtime）。**第八轮 09:48:49.491 已复验** SELECT、长查询取消、关闭查询 tab 隔离（13–15）。不得把第五轮结论套到其它 binary | 同步 block_on 占住 UI 后再打标的路径已替换 |
| D2 | 多查询 tab 独立上下文 | 第四轮随 Workspace 模型 | 是 | 未验 | |
| A1 | 未配置密钥时明确提示，不编造回答 | 是 | 是 | 第五轮 01:53:42 已过（该 mtime）。第七轮 04:25:01 未测。**第八轮 09:48:49.491 已过**（17-no-mock-ai-unconfigured.webp） | |
| A2 | 真实 provider 调用 | 正常UI显式配置+memory-only key→已提取真实client/官方tool loop；127合成HTTP/SSE/真实GPUI审批PTY已测 | 本地协议/GPUI自动是；外部模型否 | 新provider GUI待父；真实云未验 | 不自动探测/不读正式凭据，不把协议服务叫AI智力 |
| A3 | 复用官方编排而非另造 mock 业务 | 第六轮提取 `InternalOrchestrator`；第七轮把批准后的真实 fixture PTY 输出/退出码经 OSC 133 绑回对应 tool call，去掉成功路径 stub。第八轮 IR 跟进扫描全部 User 意图后再提议第二条，仍须确认 | 是（official-pty-tool-result-ok live-osc133-exit-code-ok official-multi-step-second-proposal-ok official-multi-step-cancel-no-write-ok） | **第六轮 02:59:01 不是全过**。**第七轮 04:25:01 部分通过**。**第八轮 09:48:49.491 部分通过**：命令栏多步真实回传已过（18–22）；直通完整链路未验（粘贴失败，23） | 不是整树链接官方 crate；无前端 Shell Agent / 官方 observing / 真实云。见 docs/ROUND8.md。不得写全绿 |
| T8 | 直通终端剪贴板粘贴（Ctrl+Shift+V / 可见入口；遵守 bracketed paste；不插入/剥静默不可见字符） | 8b：Ctrl+V / Ctrl+Shift+V / Shift+Insert / 工具栏「粘贴」；DEC 2004 包裹；不插入 U+2060；粘贴 CR 不路由 AI | 是（self-test：terminal-paste-bracketed-ok terminal-paste-preserves-text-ok terminal-paste-no-auto-exec-ok） | **08 轮 09:48:49.491 失败**（23）。**8b 10:19:04.964 仅自动测试已过，桌面 GUI 未验**。**第九轮 10:26:23 桌面仍未填入**（Ctrl+Shift+V /「粘贴」）。**第十轮 10:40:56 部分通过**：Ctrl+Shift+V 与工具栏「粘贴」都插入完整 11 字且无 U+2060，未自动执行；命令栏粘贴只进底栏。**关键失败：** 直通粘贴后 Enter 未进 AI，bash `command not found`（04）。旧 self-test 只测了 `echo …`+自写 CR 与手写 typed_line，所以自动绿、GUI 红。第十一轮（10:57:42）已补活夹具 paste+Enter 路由测试与 Ctrl+U 清行；**10:57:42 桌面部分通过**：空闲直通完整中文 Enter 进 AI 已过。**未过：** top 粘贴后 Ctrl+C / `q` 退不出（05a/08），多行与命令栏未测。第十二轮（11:15:01）补焦点归还、控制键回退写入 PTY、TUI 多行摊 CR；self-test `terminal-top-paste-q-ctrl-c-ok` 已过，**该 binary GUI 未验**。第十三轮（12:23:15，`round13-inline-light-term`）浅色会话树与内联思考/待确认，self-test `terminal-inline-ai-ok` 已过，**GUI 未验** | 官方直通 Ctrl+V 亦粘贴；Ctrl+C 仍给终端。粘贴 ≠ IME。见 `docs/ROUND11.md` / `docs/ROUND12.md` |
| IME | 中文输入法合成上屏 | 未做 | 否 | 未验（16）。粘贴通过也不等于 IME 通过 | 不标通过；不装输入法、不改布局 |
| P0 | 完整 P0 / 全功能可用 | 否 | — | 否 | 不得宣称 |
