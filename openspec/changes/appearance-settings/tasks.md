# 任务清单（appearance-settings）

> 顺序：前端状态/应用层 → 视觉基础与通用控件 → 设置页重构 → 主题/强调色/既有项修复 → 细粒度密度与侧栏 → 字体系统 → 窗口材质（Rust → 前端 → CSS）→ 收尾与验收。
> 每完成一组即跑对应验证，最后统一跑门禁。

## 1. 状态模型与统一应用层（地基）

- [ ] 1.1 `frontend/src/stores/settingsStore.ts`：新增 `sidebarPosition`、`uiFontFamily`、`uiFontSize`、`monoFontFamily`、`readingFontFamily`、`dataGridFontFamily`、`customAccentHex`、`terminalFontMode`、`codeFontMode`、`windowMaterial`、`windowMaterialOpacity`、`motionLevel`、`densityScale`、`densityRegions` 字段、默认值、actions；`uiDensity` 扩展为 `compact | standard | comfortable | custom`；persist 版本 2→3 迁移与 `partialize` 补齐；clamp/规范化函数
- [ ] 1.2 新增 `frontend/src/lib/densityTokens.ts`：密度预设表（compact/standard/comfortable 的 scale+regions）、`clampDensityScale`（0.80–1.20 步进 0.02）、`clampDensityRegions`（0.85–1.15 步进 0.05）、`matchDensityPreset`（数值匹配回预设名）、`computeDensityFactors`、`densityTokensFor`（Stage 预览用纯数值表）
- [ ] 1.3 新增 `frontend/src/lib/appearanceApply.ts`：`applyAppearanceToDocument(state)` 统一写 `data-theme`/`data-density`/`data-sidebar-position`/`data-motion` 与 `--density-scale`/`--density-nav`/`--density-control`/`--density-row`/`--density-panel`、`--accent*`/`--border-focus`/`--font-ui`/`--font-mono-stack`/`--font-reading`/`--font-data-grid`/`--font-size`/`--material-alpha`；`resolveTerminalFont` / `resolveCodeFont` 场景解析；`buildAccentPalette`、`buildFontStack`
- [ ] 1.4 `settingsStore` 的 `setTheme`/`setAccentColor`/`setUiDensity`/新 setter（含 `setDensityScale`/`setDensityRegion`/`applyDensityPreset`）、`onRehydrateStorage`、`initSettings` 统一改调 `applyAppearanceToDocument`；保留旧导出 `reapplyDocumentAccentColor`
- [ ] 1.5 扩展 `frontend/src/lib/appearanceSync.ts`：snapshot/validator/apply/发布比较补齐全部外观新字段（densityScale/densityRegions/字体/材质/动效/侧栏），新字段可选校验兼容旧快照
- [ ] 1.6 单测：`settingsStore` 外观字段默认值/迁移/clamp/DOM 属性断言；`densityTokens` 预设匹配与边界值；`appearanceSync` 新字段往返与非法快照拒绝
- [ ] 验证：`cd frontend && npx vitest run src/stores src/lib/appearance*.test.ts src/lib/densityTokens.test.ts`、`npx tsc -b`

## 2. 视觉基础：设计令牌与通用控件

- [ ] 2.1 `tokens.css`：`--sp-1..12` 改为 `calc(基准 * var(--density-scale))`；新增语义控件令牌（`--control-h-sm/md/lg`、`--control-pad-x`、`--row-py`、`--menu-item-h`、`--topbar-h`、`--sidebar-item-size`、`--sidebar-pad-y`、`--tab-h`、`--statusbar-h`、`--tree-row-h`、`--list-row-h`、`--table-row-h`、`--panel-header-h`、`--panel-pad`、`--card-pad`）并分别绑定 nav/control/row/panel 因子
- [ ] 2.2 `tokens.css`：新增层次令牌 `--shadow-sm/md/lg`、`--border-hairline`、`--focus-ring`、`--selection-bg`（浅/深双主题分别校准）；`--border-focus: var(--accent)`
- [ ] 2.3 新建 `components/settings/SegmentedControl.tsx`：滑动选中块 180ms 缓动 + 键盘方向键 + ARIA `radiogroup` + 禁用态；单测
- [ ] 2.4 新建 `components/settings/DensityRulerSlider.tsx`：刻度/预设锚点/百分比气泡/步进按钮/吸附/按住对照标准；单测（键盘步进、clamp、吸附）
- [ ] 2.5 新建 `components/settings/AccentPicker.tsx`：8 色圆形色点 + 自定义 popover（原生取色器 + hex 输入校验 + 最近使用）+ 主题包锁定禁用态
- [ ] 2.6 新建 `components/settings/MaterialPicker.tsx`：5 张材质缩略卡片（桌面背景 + 迷你窗口 + CSS 模拟效果）、选中描边、不支持灰显 + tooltip
- [ ] 2.7 新建 `components/settings/FontSceneEditor.tsx`：场景字体行（模式分段器 + 自定义字体下拉）；`FontFamilySelect` 增加「默认（跟随系统栈）」项
- [ ] 验证：组件 RTL 测试；`npx tsc -b`

## 3. 设置页重构与 i18n

- [ ] 3.1 新建 `frontend/src/modules/settings/AppearanceSection.tsx` 与 `modules/settings/appearance/`（`AppearancePreviewStage`、`ThemeAccentGroup`、`FontGroup`、`DensityGroup`、`MaterialGroup`、`MotionGroup`）；`SettingsPanel.tsx` 的 appearance 块替换为 `<AppearanceSection />`，删除局部 `uiDensity`/`sidebarPos` 假状态
- [ ] 3.2 分组卡片布局与页头：「外观」标题 + 「已即时生效」轻量状态点 + 恢复默认外观（inline 二次确认）；各分组卡片 hairline 边框 + `--shadow-sm` + 分组重置
- [ ] 3.3 `AppearancePreviewStage.tsx`：桌面渐变背景上的迷你窗口（侧栏/顶栏/主按钮/输入框/迷你表格/正文与代码样句），用 `densityTokensFor` 内联覆盖局部 CSS 变量，实时反映主题/强调色/字体/密度/侧栏/材质透明度；底部摘要文案
- [ ] 3.4 `i18n/locales/zh-CN/settings.ts` 与 `en-US/settings.ts`：新增 `settings.appearance.*` 全量 key；替换外观页及新组件中的硬编码中文
- [ ] 3.5 把 `UiScaleControl` 从「常规」页迁入「外观 → 布局与密度」（沿用 `settings.uiScale.*` key）
- [ ] 验证：`npx tsc -b`；`AppearanceSection` RTL 测试（切换密度/侧栏/主题断言 store 与 DOM 属性）；浅/深主题截图走查外观页

## 4. 主题与强调色修复

- [ ] 4.1 强调色预设扩充为 8 色（增 `teal`/`pink`/`amber`）+ `custom` 自定义 hex；更新 `ACCENT_PRESETS`/`ACCENT_ORDER` 与 i18n
- [ ] 4.2 全仓替换约 38 处 `#007aff` 硬编码为 `var(--accent)`/语义 token（含 CSS 与 TSX），核对选中态/链接/焦点环/开关跟随强调色
- [ ] 4.3 主题包锁定体验：`data-plugin-theme="1"` 时强调色控件禁用并显示说明 + 跳转插件中心；`pluginTheme.ts` 去除主题后恢复用户强调色（补测试）
- [ ] 4.4 浅色主题下 Splash / 启动窗口底色修正（配合第 7 节透明窗口），消除浅色主题启动闪深色
- [ ] 4.5 轻/深主题硬编码颜色审计：修复 top 问题（`global.css` 深色写死背景/边框/白字），记录遗留清单
- [ ] 验证：手动切主题/强调色逐页抽查 + `npx vitest run`

## 5. 细粒度界面密度与侧栏位置

- [ ] 5.1 主壳密度适配（A 阶段）：`.sidebar`/`.sidebar-item`/`.sidebar-top-chrome`/`.topbar`/`.topbar-tab`/`.status-bar` 用 nav 令牌；`.settings-nav-item` 用 nav；`.setting-row` 用 `--row-py`/control；通用按钮/输入框/下拉/菜单项用 control 令牌（`global.css`、`chrome-flush.css`、`workbench.css`）
- [ ] 5.2 `DensityGroup.tsx`：预设分段器 + 主系数刻度尺滑块（80–120%，2% 步进，百分比气泡、−/+ 按钮、按住对照标准、重置）；拖动自动置 `custom` 并实时重算因子
- [ ] 5.3 分区微调折叠面板：导航与侧栏 / 控件与表单 / 列表与表格 / 内容与面板 四行滑块（85–115%，5% 步进）+ 各行重置 + 说明文案；`densityTokensFor` 驱动实时样品条（输入框/按钮/菜单项/表格行）
- [ ] 5.4 侧栏位置：`html[data-sidebar-position="right"]` 翻转 `.app` grid、`.sidebar` 边框与 `.sidebar-top-chrome` 边距；分段器带迷你侧栏图标；macOS 禁用右侧并提示
- [ ] 5.5 密度 B 阶段：`WorkbenchPanelHeader`/`WorkbenchActionButton`（`primitives/`）用 panel/control 令牌；`module-sidebar.css`、`sidebar-tree.css`（`--tree-row-h`）、`moduleWorkspaceLayout.css`、dockview tab（`--tab-h`）、数据表格行高（`--table-row-h`）/列表行（`--list-row-h`）
- [ ] 5.6 密度 C 阶段（按模块分批）：`database.css`、`terminal.css`、`docker.css`、`server.css`、`knowledge.css` 高频行/工具条/面板 padding 换 token；关键小件（图标/关闭按钮/开关）锁定不缩放并补 `min-width/min-height`
- [ ] 5.7 边界巡检：0.80 / 0.88 / 1.00 / 1.10 / 1.20 与四区域极值组合，在设置页/终端/数据库/工作区窗口截图对比，修截断/换行/挤压
- [ ] 验证：预设切换 + 细调 + 分区微调 + 按住对照 + 重置/重启保持；侧栏左右切换无错位；工作区独立窗同步

## 6. 字体系统

- [ ] 6.1 `tokens.css` + `global.css @theme`：`--font-mono-stack`/`--font-mono` 改为引用式令牌；确认 `body`/`button`/`input`/Tailwind `font-sans`/`font-mono` 均跟随
- [ ] 6.2 场景字体接线：`hooks/useTerminal.ts`、`modules/docker/hooks/useDockerContainerExecTerminal.ts`、`useDockerHostShellTerminal.ts` → `resolveTerminalFont`；`CodeEditor.tsx`、`sqlEditorTheme.ts`、`SqlToolbarLeftControls.tsx`、`sqlEditor/editor/Editor.tsx`、`TablePreviewQuerySqlInput.tsx` → `resolveCodeFont`
- [ ] 6.3 数据表格（`--font-data-grid`）、AI 正文/知识库阅读/内容预览（`--font-reading`，代码块仍等宽）、日志查看器跟随等宽字体；数据表格数字 `tabular-nums`
- [ ] 6.4 `FontGroup.tsx`：标准字体（默认/自定义 + `FontFamilySelect`）、标准字号分段器、等宽字体、字体样张卡（正文/代码/数字实时渲染）、分场景字体四组折叠明细（终端/代码编辑器/数据表格/AI 与文档；终端行附「更多终端选项 →」跳转）
- [ ] 验证：逐场景切换字体/缺字体回退/终端与 SQL 编辑器渲染正常；`npx vitest run`、`npx tsc -b`

## 7. 窗口材质（Tauri 桌面）

- [ ] 7.1 `src-tauri/Cargo.toml` 增加 `window-vibrancy = "0.6"`；新增 `src-tauri/src/commands/appearance.rs`：`WindowMaterialCapabilities`/`AppliedWindowMaterial` 类型、Windows build 检测（winreg）、平台支持矩阵与 clear/apply 实现（Windows 用 window-vibrancy；macOS apply_vibrancy；Linux 返回 none）
- [ ] 7.2 两条命令 `appearance_window_capabilities` / `appearance_apply_window_material`（遍历 main/workspace-window-*/module-window-*，跳过 quick-launcher/splash；同步 `window.set_theme`）；`lib.rs` 双清单注册；`crates/omnipanel-server/src/system_cmds.rs` 补 Web 降级实现；`npm run gen:bindings` + `npm run check:ipc-registry`
- [ ] 7.3 透明窗口改造：`tauri.conf.json`/`tauri.windows.conf.json` 主窗 `transparent: true` 与背景色调整；`workspace_window.rs`/`module_window.rs` 建窗 `.transparent(true)` 并移除固定深色 `background_color`/`set_background_color`；核对 Splash/boot splash CSS 铺底
- [ ] 7.4 Rust 单测：build number → 支持材质列表映射；材质名解析与降级返回
- [ ] 7.5 前端 `stores/appearanceRuntimeStore.ts` + `lib/appearanceRuntime.ts`：启动探测、设置变更/主题变化防抖应用、`effectiveMaterial` 写 `data-window-material`、失败降级与原因透出；非 Tauri 直接 none；单测 mock 命令
- [ ] 7.6 `tokens.css` + CSS 材质层：抽取 `--*-solid` 原始色；材质态按 `--material-alpha` 层次化覆盖 `--bg`（chrome 更透）/`--surface`（内容适中）/浮层保持 ≥92%；`--border-hairline` 发丝高光；`body` 透明；壳层/设置导航/子窗/浮层透明表面审计；代码/终端保持高实度
- [ ] 7.7 `MaterialGroup.tsx`：材质卡片组 + 不透明度滑块（50–100%，仅非 none 可用）+ 能力说明/降级提示条；接入 `AppearanceSection` 与 Stage 预览
- [ ] 7.8 多窗口与主题联动验证：主窗/工作区独立窗/模块窗材质一致；浅/深主题切换后材质明暗跟随
- [ ] 验证：Windows 真机切换 不透明/Mica/Mica Alt/Acrylic/Blur（Win11 本机）；拖动/缩放/最大化/多屏/全屏；重启记忆；强制模拟旧 build 走降级提示

## 8. 收尾与门禁

- [ ] 8.1 动效：`MotionGroup.tsx` 三档（完整 / 精简 / 关闭）+ `html[data-motion]` CSS 规则（`off` 关闭非必要动画、`reduced` 80ms 去位移）并尊重 `prefers-reduced-motion`
- [ ] 8.2 `frontend/index.html` 早期外观脚本：预置 theme/density（含主系数+分区系数内联查表）/sidebar/字体/字号/动效（不预置材质），验证冷启动无闪烁
- [ ] 8.3 详情面板形态覆盖审计：把手写 `drawer`/`docker-drawer` 的 7 个文件迁移到 `DetailPanelShell`（或说明不适用项），保证「详情面板默认形态」全局生效
- [ ] 8.4（可选加分项）外观方案快捷卡片（默认 / 云母通透 / 极简浅色 / 暖黑专注），一键组合外观参数
- [ ] 8.5 全量验证：`cd frontend && npx tsc -b`（零 error）、`npx vitest run`、`npm run check:ipc-registry`、`cargo fmt --all --check`、`cargo check --workspace`、`cargo test -p omnipanel-app`（如可跑）
- [ ] 8.6 Windows 真机验收清单逐项勾选：密度预设/细调/分区/边界值 / 侧栏左右 / 全部字体场景 / 8+自定义强调色 / 5 种材质与透明度 / 浅深主题 / 子窗口同步 / 重启持久化 / 启动无闪烁 / 外观页浅深双主题视觉走查（对比度、无跳动、键盘可达）

## 后续（本期不做）

- 窗口圆角 / 阴影自定义、背景图、更多材质预设、主题包可视化编辑器
- 全量模块 CSS 像素审计（剩余低频页面）