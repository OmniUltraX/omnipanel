# 外观配置系统完善：让每一项外观配置真正生效，并把「外观」做成高级、优雅、可细调的视觉中心

## 目标

1. **修复现有「外观」页的假控件**：界面密度、侧栏位置当前只是组件内 `useState`，既不持久化也不影响 DOM/CSS；主题、强调色、详情面板形态虽有接线，但存在覆盖不全、被主题包吞掉、原生窗口底色不跟随等问题。全部收敛到 settingsStore 单一事实源，实时生效、可持久化、跨窗口同步。
2. **界面密度做细**：不再只有「紧凑 / 标准 / 舒适」三档，而是「预设 + 连续细调 + 分区域微调」三层控制——主密度系数 80%–120%（2% 步进），并可分别微调「导航与侧栏 / 控件与表单 / 列表与表格 / 内容与面板」四个区域（85%–115%）；CSS 令牌全部由密度系数实时计算，任意档位都对齐、不破版。
3. **扩展并打磨完整外观配置**：
   - **字体系统**：标准界面字体 + 标准字号、等宽字体，以及分场景字体（终端 / 代码编辑器 / 数据表格 / AI 与文档正文 / 日志），支持「跟随标准」「跟随等宽」「自定义」。
   - **侧栏位置**：左侧 / 右侧，真正翻转主壳 grid 布局。
   - **窗口材质（Tauri 桌面）**：不透明 / 云母 Mica / 云母 Alt / 亚克力 Acrylic / 背景模糊 Blur，附带材质不透明度、跟随明暗主题、系统能力探测与不支持时的降级提示；材质表面做层次化透明与发丝高光描边，保证高级感与可读性。
   - **颜色与动效**：强调色扩展至 8 预设 + 自定义取色（即时派生 hover/active/soft 与焦点环）；动效强度（完整 / 精简 / 关闭）。
4. **高级、优雅的外观体验本身**：重做「外观」页为带实时预览台的视觉中心——顶部迷你窗口 Stage 同时呈现主题、强调色、字体、密度、材质；所有调项使用有质感的控件（滑动分段器、刻度尺滑块、字体样张、材质卡片、色板），即时生效、无保存按钮、含恢复默认与按住对照，浅色/深色两套主题同等打磨。
5. **提升可维护性**：把外观相关逻辑从 2400+ 行的 `SettingsPanel.tsx` 抽出为独立模块；所有配置走统一 `applyAppearanceToDocument`，新增 i18n 与单测，补齐启动防闪烁与跨窗口同步。

## 非目标（Non-goals）

- 不在本期重写全部模块 CSS（`global.css` 738KB、`database.css` 323KB 等）的硬编码像素；密度采用「tokens → 主壳 → 工作台 → 高频模块逐批收敛」，不追求一次性 100% 替换。
- 不做主题编辑器 / 主题商店 UI（插件主题包沿用现有插件中心与 `themePackId` 机制）。
- 不做 Linux 原生毛玻璃（Win/macOS 之外统一降级为不透明，UI 灰显说明）。
- 不做窗口背景图、自定义标题栏布局、面板左右停靠等结构性布局改造。
- 不改动工作台既有扁平硬朗视觉规范（4px 圆角、`WorkbenchActionButton` 等）。

## 背景与动机

当前「设置 → 通用 → 外观」页面（截图）提供 5 项配置：主题、强调色、详情面板默认形态、界面密度、侧栏位置，但逐项核对代码后发现多数是「摆设」：

| 配置项 | 代码现状 | 结论 |
|---|---|---|
| 界面密度 | `SettingsPanel.tsx:937` 用局部 `useState("标准")`；store 有 `uiDensity`/`setUiDensity` 但 setter 只 `set({ uiDensity })`，无任何 DOM 属性或 CSS 变量；`tokens.css` 的 `--sp-*` 固定写死 | **完全无效**，不持久化、不生效，且只有三档太粗 |
| 侧栏位置 | `SettingsPanel.tsx:938` 局部 `useState("左侧")`；store 无字段（0 处引用）；`.app` 固定 `grid-template-columns: var(--sidebar-w) 1fr` | **完全无效** |
| 主题 | 已接线：`data-theme` + `tokens.css` 浅色覆盖；但原生窗口背景在 `tauri.conf.json` / `workspace_window.rs` 固定深色，浅色主题启动/露出闪深色；部分颜色硬编码；主题包插件接管时强调色被锁定 | 部分生效，体验不一致 |
| 强调色 | 已写入 `--accent*`（全仓库 1494 处 `var(--accent)` 引用）；但仍有 38 处 `#007aff` 硬编码、`--border-focus` 固定 `#007aff`；`data-plugin-theme="1"` 时 `applyDocumentAccentColor` 直接 return，改色无任何反应也无提示 | 大部分生效，有死角与静默失效 |
| 详情面板默认形态 | store + `DetailPanelShell` 已接线；但全仓库仅 `components/server/ProcessDetailDrawer.tsx`、`modules/database/workspace/DatabaseTablesPanel.tsx` 使用 `DetailPanelShell`，仍有 7 个文件手写 `drawer`/`docker-drawer` | 仅少数页面生效 |
| 跨窗口同步 | `appearanceSync.ts` 白名单只含 theme/themePackId/accentColor/locale/uiScale/uiDensity，无新字段；`index.html` 无早期外观脚本，启动有闪烁 | 需随新字段扩展 |

在此基础上，用户明确希望：界面密度更细、整个外观配置高级优雅、最终效果美观，并继续扩展字体、材质等能力。

## What Changes

- **settingsStore 外观模型**：新增 `sidebarPosition`、字体（`uiFontFamily`/`uiFontSize`/`monoFontFamily`/`readingFontFamily`/`dataGridFontFamily` 及终端/代码编辑器「跟随等宽」模式）、细粒度密度（`densityScale` + `densityRegions{nav,control,row,panel}` + 预设 `uiDensity`）、`windowMaterial`、`windowMaterialOpacity`、`reduceMotion`（off/reduced/full 或三档）、自定义强调色；persist 版本升至 3 并迁移。
- **统一文档应用层**：新增 `lib/appearanceApply.ts`，一次写入 `data-theme` / `data-density` / `data-sidebar-position` / `data-window-material` / `data-reduce-motion` 与全部 CSS 变量（含 `--density-scale` / `--density-nav` / `--density-control` / `--density-row` / `--density-panel`）；setter、水合、`initSettings`、跨窗快照共用。
- **CSS 设计令牌**：`tokens.css` 改为「基础值 × 密度系数」的 calc 表达式 + 语义控件令牌 + 材质半透明表面令牌 + 层次/阴影/焦点环令牌；`global.css` / `subwindow.css` / `workbench.css` 等适配侧栏翻转、密度、材质与高级观感。
- **窗口材质**：Rust 新增 `commands/appearance.rs`（能力探测 + 应用窗口材质，基于已锁定的 `window-vibrancy 0.6.0`）；主窗与子窗创建改为 `transparent: true`；前端 `lib/appearanceRuntime.ts` 负责探测、应用、降级与主题联动。
- **设置界面重做**：抽出 `modules/settings/AppearanceSection.tsx`，顶部「实时预览 Stage」+ 分组卡片「主题与配色 / 字体 / 布局与密度 / 窗口材质 / 动效」，全部走 store + i18n，新增高级感控件与字体/密度/材质预览。
- **补齐既有能力**：强调色预设扩充与自定义、聚焦环跟随强调色、主题包锁定提示、详情面板手写抽屉迁移、启动早期外观脚本防闪烁。

## Capabilities

### New Capabilities

- `appearance-settings`: 外观配置统一状态模型、文档应用、持久化、跨窗口同步与设置页交互（主题 / 强调色 / 字体 / 细粒度密度 / 侧栏位置 / 材质 / 动效）。
- `window-material`: Tauri 桌面窗口材质（Mica / Mica Alt / Acrylic / Blur）能力探测、应用、主题联动与降级。

### Modified Capabilities

- `unify-module-left-sidebar`: 模块左侧栏等组件复用密度令牌（不改变三层结构规范）。
- 主题/强调色链路：`settingsStore` + `pluginTheme` + `tokens.css` 协作关系补齐（插件主题锁定强调色时显式提示）。

## 成功标准

1. 「外观」页每一项配置都实时可见生效，重启应用后保留，主窗与工作区独立窗/模块窗保持一致；Web 版不报错（材质项灰显）。
2. **细粒度密度**：预设三档（紧凑 / 标准 / 舒适）可一键切换；拖动主密度系数 80%–120% 实时变化且界面不破版（不重叠、不截断、不溢出）；四个区域可独立微调 85%–115%；任意组合可重置回预设；侧栏、顶栏、状态栏、设置页行、按钮/输入框/下拉、菜单、工作台面板头与表格行全部响应。
3. 侧栏可切到右侧：grid 翻转、分隔线方向正确、logo 拖拽区与导航交互不受影响（macOS 保持左侧并说明原因）。
4. 字体配置：标准字体/字号全局生效；等宽字体影响日志/代码/JSON 等；终端、代码编辑器、数据表格、AI 与文档正文各自可跟随全局或自定义；缺字体时回退到默认栈不崩排版。
5. 强调色：8 预设 + 自定义色全链路生效（按钮、选中态、链接、焦点环、开关等），主题包占用时提示清晰而非静默无效。
6. 窗口材质：Windows 11 任意时刻可在不透明 / Mica / Mica Alt / Acrylic / Blur 间切换并即时生效；切换浅/深主题时材质明暗跟随；不支持的系统版本/平台给出明确降级提示且窗口仍可读；重启后记忆；工作区独立窗与模块窗材质一致；不透明模式视觉与当前一致，启动无黑白闪烁。
7. **视觉品质**：外观页具备实时预览 Stage 与统一高级质感控件，浅/深主题下对比度满足 WCAG AA、切换无布局跳动、控件键盘可达；材质模式下文字清晰可读、表面层次分明。
8. `cd frontend && npx tsc -b` 零 error；新增 vitest 用例通过；`npm run check:ipc-registry`、`cargo fmt --all --check`、`cargo check --workspace` 通过。

## Impact

- **前端**：`frontend/src/stores/settingsStore.ts`、`lib/appearanceSync.ts`、新增 `lib/appearanceApply.ts` / `lib/densityTokens.ts` / `lib/appearanceRuntime.ts`、`modules/settings/AppearanceSection.tsx` 及 `components/settings/appearance/*`、`styles/tokens.css`、`styles/global.css`、`styles/subwindow.css`、`styles/workbench.css`、`index.html`、终端/数据库/日志等字体消费点、`i18n/locales/{zh-CN,en-US}/settings.ts`。
- **后端（Tauri）**：新增 `src-tauri/src/commands/appearance.rs`；`src-tauri/Cargo.toml` 增加 `window-vibrancy`（Cargo.lock 已存在 0.6.0）；`lib.rs` 双清单注册；`tauri.conf.json` / `tauri.windows.conf.json` / `workspace_window.rs` / `module_window.rs` 透明窗口与背景色调整；`crates/omnipanel-server/src/system_cmds.rs` 补 Web 端降级实现；运行 `npm run gen:bindings` 重新生成 `frontend/src/ipc/bindings.ts`。
- **无数据库 / 凭据 / 生产环境变更**；外观配置仅存本地 localStorage（既有 `omnipanel-settings`）。
- 影响 Phase：全产品壳层与设置页；不涉及业务模块路由与数据链路。