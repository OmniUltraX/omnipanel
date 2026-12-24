# 外观配置系统设计（appearance-settings）

## 1. 总体架构与数据流

```
设置页 AppearanceSection（受控组件，全部绑定 store）
        │ 调用 setXxx action
        ▼
settingsStore（settingsStore.ts，persist v3，单一事实源）
        │
        ├─► applyAppearanceToDocument(state)          [lib/appearanceApply.ts]
        │      · html[data-theme] / [data-density] / [data-sidebar-position]
        │      · [data-window-material] / [data-reduce-motion]
        │      · :root 行内 CSS 变量：
        │        --accent* / --border-focus / --font-* / --font-size / --material-alpha
        │        --density-scale / --density-nav / --density-control / --density-row / --density-panel
        │      └─ CSS tokens（calc 派生）→ global.css / subwindow.css / workbench.css 实时生效
        │
        ├─► appearanceRuntime（订阅 windowMaterial / resolved / opacity）
        │      ├─ invoke commands.appearanceWindowCapabilities()   启动探测
        │      └─ invoke commands.appearanceApplyWindowMaterial()  Tauri 桌面窗口
        │             └─ window-vibrancy：Mica / Tabbed / Acrylic / Blur
        │
        └─► appearanceSync（主窗广播全量快照 → 工作区窗 / 模块窗 / 快捷启动）
               └─ applyAppearanceSnapshot → 同走 store action → 同一套应用逻辑

启动：index.html 内联早期脚本（读 localStorage 预置 theme / density 系数 / sidebar / fonts / reduce-motion）
      → React 水合 → initSettings() → initAppearanceRuntime()（探测能力 + 应用材质）
```

边界划分：
- **纯前端**：所有状态、DOM 应用、密度/字体/侧栏/材质 CSS、设置 UI。放在 `frontend/src`，不依赖业务 crate。
- **Tauri 薄桥接**：`src-tauri/src/commands/appearance.rs` 只做「系统能力探测 + 对窗口句柄调用 window-vibrancy」，不持有配置状态（配置事实源仍是前端 localStorage）。
- **Web 版**：`crates/omnipanel-server/src/system_cmds.rs` 提供同名命令的降级实现（`supported: []`、`applied: "none"`），保证前端同一套调用不报错。

## 2. 数据模型（settingsStore，persist version 3）

```ts
export type UiDensity = "compact" | "standard" | "comfortable" | "custom";
export type DensityRegion = "nav" | "control" | "row" | "panel";
export interface DensityRegions { nav: number; control: number; row: number; panel: number; }
export type SidebarPosition = "left" | "right";
export type WindowMaterial = "none" | "mica" | "mica-alt" | "acrylic" | "blur";
export type AccentPreset = "blue" | "green" | "orange" | "red" | "purple" | "teal" | "pink" | "amber";
export type AccentColor = AccentPreset | "custom";
export type MotionLevel = "full" | "reduced" | "off";

// 细粒度密度（连续可调，预设只是快捷锚点）
uiDensity: "standard";                     // 当前命中的预设；手动微调后自动变 "custom"
densityScale: 1;                           // 主密度系数 0.80–1.20，步进 0.02（21 档）
densityRegions: { nav: 1, control: 1, row: 1, panel: 1 }; // 分区系数 0.85–1.15，步进 0.05

// 外观新增字段（默认值保持现状不变）
sidebarPosition: "left";
uiFontFamily: "";            // "" = 现有默认栈（Maple Mono NF CN → system-ui …）
uiFontSize: 13;              // 12 / 13 / 14 / 15
monoFontFamily: "";          // "" = 现有默认等宽栈
readingFontFamily: "";       // "" = 跟随标准字体（AI 正文 / 知识库阅读 / 内容预览）
dataGridFontFamily: "";      // "" = 现有 Geist 数据表栈
customAccentHex: "";         // accentColor === "custom" 时有效，#rrggbb
terminalFontMode: "custom";  // "custom" 用 terminalFontFamily（保持现状默认）；"mono" 跟随 monoFontFamily
codeFontMode: "custom";      // 同上，作用于 sqlEditorFontFamily（代码编辑器 / SQL / JSON / YAML）
windowMaterial: "none";
windowMaterialOpacity: 80;   // 50–100，表面 alpha 百分比
motionLevel: "full";         // 替代单一 reduceMotion 开关：完整 / 精简 / 关闭

// 既有字段继续复用，不建第二份事实源：
// terminalFontFamily / terminalFontSize / terminalLineHeight
// sqlEditorFontFamily / sqlEditorFontSize / sqlEditorLineHeight
// databaseTableGridFontSize / theme / themePackId / accentColor / detailPanelMode / uiScale
```

预设定义（`lib/densityTokens.ts`）：

| 预设 | densityScale | nav | control | row | panel |
|---|---|---|---|---|---|
| compact 紧凑 | 0.88 | 0.94 | 0.92 | 0.90 | 0.90 |
| standard 标准 | 1.00 | 1.00 | 1.00 | 1.00 | 1.00 |
| comfortable 舒适 | 1.10 | 1.04 | 1.06 | 1.08 | 1.06 |

行为规则：点击三档预设 → 写入预设对应的 scale/regions；拖动任一细调滑块 → `uiDensity` 置为 `"custom"`（若数值恰好落回某预设，则回写该预设名）；提供「重置为默认」按钮；「按住对照标准」按住时临时预览标准密度、松手还原（不落盘）。

迁移与校验：
- `persist.version` 2 → 3：新字段补默认值；`uiDensity` 非法值规范化回 `"standard"`；`densityScale` clamp 到 [0.80, 1.20] 并按 0.02 取整；`densityRegions` 各值 clamp [0.85, 1.15] 按 0.05 取整；`uiFontSize`/`windowMaterialOpacity` clamp；保留原 `theme`/`accentColor` 值；旧 `reduceMotion` 布尔若存在迁移为 `motionLevel`。
- `partialize` 补齐全部新字段；`resolved` 仍不持久化。
- `appearanceSync.ts` 的 `isAppearanceSnapshot` 扩展为可选字段校验（旧快照缺新字段时保留本地值，不判失败）。

## 3. 统一文档应用（lib/appearanceApply.ts）

```ts
export function applyAppearanceToDocument(s: SettingsState) {
  const root = document.documentElement;
  // 主题（含 system → matchMedia）
  root.setAttribute("data-theme", resolved);
  // 密度 / 侧栏 / 动效 / 材质（材质属性写「生效值」，由 runtime 确认后写入）
  root.setAttribute("data-density", s.uiDensity);
  root.setAttribute("data-sidebar-position", s.sidebarPosition);
  root.setAttribute("data-motion", s.motionLevel);
  // 密度因子：主系数 × 分区系数，CSS 用 calc 派生全部尺寸
  const scale = clampDensityScale(s.densityScale);
  const r = normalizeDensityRegions(s.densityRegions);
  root.style.setProperty("--density-scale", String(scale));
  root.style.setProperty("--density-nav", String(scale * r.nav));
  root.style.setProperty("--density-control", String(scale * r.control));
  root.style.setProperty("--density-row", String(scale * r.row));
  root.style.setProperty("--density-panel", String(scale * r.panel));
  // 强调色（主题包接管时保留包值，不覆盖）
  applyAccentVars(root, s);           // --accent / -hover / -active / -soft / --border-focus / --color-accent*
  // 字体栈（空值回退默认栈）
  root.style.setProperty("--font-ui", buildStack(s.uiFontFamily, UI_FALLBACK));
  root.style.setProperty("--font-mono-stack", buildStack(s.monoFontFamily, MONO_FALLBACK));
  root.style.setProperty("--font-reading", s.readingFontFamily
    ? `"${s.readingFontFamily}", ${buildStack(s.uiFontFamily, UI_FALLBACK)}` : "var(--font-ui)");
  root.style.setProperty("--font-data-grid", s.dataGridFontFamily
    ? `"${s.dataGridFontFamily}", ${UI_FALLBACK}` : DATA_GRID_FALLBACK);
  root.style.setProperty("--font-size", `${clampUiFontSize(s.uiFontSize)}px`);
  root.style.setProperty("--material-alpha", `${clampMaterialOpacity(s.windowMaterialOpacity)}%`);
}
```

- `applyDocumentTheme` / `applyDocumentAccentColor` 等旧函数保留导出语义（`reapplyDocumentAccentColor` 仍被 `pluginTheme.ts` 调用），内部委托新实现。
- `setXxx`、`onRehydrateStorage`、`initSettings`、`applyAppearanceSnapshot` 全部只调 `applyAppearanceToDocument`，避免多处遗漏。
- 场景字体解析函数放同一模块，供 hooks/编辑器使用：
  ```ts
  resolveTerminalFont(s) // terminalFontMode === "mono" ? buildStack(s.monoFontFamily, MONO_FALLBACK) : quote(s.terminalFontFamily)
  resolveCodeFont(s)     // codeFontMode === "mono" ? ... : quote(s.sqlEditorFontFamily)
  ```
- 预览 Stage 复用同一 token 计算：`densityTokensFor(s)` 返回纯数值表（`sp1..12`、`controlH`、`rowH`、`panelPad` 等），Stage 用内联 style 局部覆盖同名 CSS 变量，不污染全局；单测可直接断言数值。

## 4. 细粒度界面密度（核心）

### 4.1 为什么不用三套硬编码档位

三档硬编码只能离散跳变、每个组件都要写三份值且难扩展。改为**因子驱动**：基础值留在 CSS，所有尺寸以 `calc(基准 × 因子)` 派生，因子由 `applyAppearanceToDocument` 写入根元素；任意 2% 细调、任意分区组合都自动成立。

### 4.2 CSS 令牌（tokens.css）

```css
:root {
  /* 密度因子（JS 行内覆盖，默认 1） */
  --density-scale: 1;
  --density-nav: 1; --density-control: 1; --density-row: 1; --density-panel: 1;

  /* 基础间距：跟随主系数，全仓 2463 处 var(--sp-*) 自动联动 */
  --sp-1: calc(4px * var(--density-scale));
  --sp-2: calc(8px * var(--density-scale));
  --sp-3: calc(12px * var(--density-scale));
  --sp-4: calc(16px * var(--density-scale));
  --sp-5: calc(20px * var(--density-scale));
  --sp-6: calc(24px * var(--density-scale));
  --sp-8: calc(32px * var(--density-scale));
  --sp-12: calc(48px * var(--density-scale));

  /* 语义控件令牌：按分区因子派生，组件不再各自写死 */
  --control-h-sm: calc(24px * var(--density-control));
  --control-h-md: calc(30px * var(--density-control));
  --control-h-lg: calc(36px * var(--density-control));
  --control-pad-x: calc(10px * var(--density-control));
  --row-py: calc(12px * var(--density-control));     /* setting-row / 表单行 */
  --menu-item-h: calc(28px * var(--density-control));

  --topbar-h: calc(44px * var(--density-nav));
  --sidebar-item-size: calc(36px * var(--density-nav));
  --sidebar-pad-y: calc(12px * var(--density-nav));
  --tab-h: calc(32px * var(--density-nav));
  --statusbar-h: calc(24px * var(--density-nav));

  --tree-row-h: calc(26px * var(--density-row));
  --list-row-h: calc(30px * var(--density-row));
  --table-row-h: calc(28px * var(--density-row));

  --panel-header-h: calc(34px * var(--density-panel));
  --panel-pad: calc(16px * var(--density-panel));
  --card-pad: calc(14px * var(--density-panel));
}
```

- 子像素由浏览器排版引擎处理，1px 边框不参与缩放（保持锐利），不引入 `round()` 兼容性风险。
- 密度**不缩放字号**（字号由「标准字号」独立控制），避免「密度 = 缩放」的混乱；`uiScale`（zoom）仍作为整体倍率独立存在。
- 映射约定：
  | 区域因子 | 作用对象 |
  |---|---|
  | `nav` | `.sidebar`（item 尺寸/间距/padding）、`.sidebar-top-chrome`、`.topbar`、`.topbar-tab`、dockview tab 栏、`.settings-nav-item`、状态栏 |
  | `control` | 按钮/输入框/下拉/复选框/开关、`.setting-row` 纵向 padding、右键菜单项、工具条按钮内边距 |
  | `row` | 数据表格行高、树节点行高、普通列表行、终端 tab 列表项 |
  | `panel` | 面板/卡片 padding、`WorkbenchPanelHeader`、抽屉与浮窗内容 padding、`.settings-section` 区块间距 |
- 分阶段收敛（不改结构、只换 token）：
  - **A 主壳与设置页**：`.sidebar*`、`.topbar*`、`.status-bar*`、`.settings-nav*`、`.setting-row`、通用 `.btn`/`.input`/`.omni-select`/菜单/弹层（`global.css`、`chrome-flush.css`、`workbench.css`）。
  - **B 工作台**：`WorkbenchPanelHeader`/`WorkbenchActionButton`、`module-sidebar.css`、`sidebar-tree.css`、`moduleWorkspaceLayout.css`、数据表格/树/列表行高。
  - **C 模块**：`database.css`、`terminal.css`、`docker.css`、`server.css`、`knowledge.css` 等只替换高频复用选择器（行、工具条、面板 padding），配合截图回归；不做全量重写。
- 质量校验：对 0.80 / 0.88 / 1.00 / 1.10 / 1.20 与区域极值组合做截图巡检，检查文本截断、按钮换行、图标挤压、滚动条、dockview 尺寸；发现破版即给对应选择器补 `min-height`/`min-width` 或固定关键图标尺寸（图标不随密度缩放）。

## 5. 字体系统

- `tokens.css`：
  ```css
  --font-ui: "Maple Mono NF CN", system-ui, ...;          /* 行内覆盖 */
  --font-mono-stack: "Maple Mono NF CN", "Berkeley Mono", "IBM Plex Mono", "Cascadia Code", ...;
  --font-mono: var(--font-mono-stack);
  --font-data-grid: "Geist Variable", "PingFang SC", ...; /* 行内覆盖 */
  --font-reading: var(--font-ui);                          /* 行内覆盖 */
  --font: var(--font-ui);
  --font-size: 13px;                                       /* 行内覆盖 */
  ```
- `global.css` 的 `@theme` 里 `--font-mono` 改为 `var(--font-mono-stack)`，`--font-sans: var(--font-ui)` 已有。
- 消费点接线：
  | 场景 | 现用来源 | 改后来源 |
  |---|---|---|
  | 界面标准字 | `--font`/`--font-ui` | `applyAppearanceToDocument` 写 `--font-ui` |
  | 等宽/日志/JSON/代码预览 | `--font-mono`（195 处） | `--font-mono-stack` 跟随设置 |
  | 终端 | `useTerminal.ts:1900`、`useDockerContainerExecTerminal.ts:46`、`useDockerHostShellTerminal.ts:45,147` 直接拼 `terminalFontFamily` | `resolveTerminalFont(store)`（跟随等宽 / 自定义） |
  | 代码编辑器 / SQL | `CodeEditor.tsx`、`sqlEditorTheme.ts`、`SqlToolbarLeftControls.tsx`、`sqlEditor/editor/Editor.tsx`、`TablePreviewQuerySqlInput.tsx` 读 `sqlEditorFontFamily` | `resolveCodeFont(store)`（跟随等宽 / 自定义） |
  | 数据表格 | `.db-*` 网格继承 `--font-data-grid` | 增加 `dataGridFontFamily` 行内覆盖 |
  | AI 正文 / 知识库阅读 / 文档预览 | 继承 `--font` | `.ai-message-list .ai-msg-body`、`.aui-md`、知识库阅读容器、内容预览 markdown 用 `var(--font-reading)`；代码块仍 `var(--font-mono)` |
  | 日志查看器 | `--font-mono` | 自动跟随等宽字体 |
- 字体下拉复用 `components/settings/FontFamilySelect.tsx`（已走 `list_system_fonts`，`fontdb` 已支持非等宽全量枚举），增加「默认（跟随系统栈）」项；无需新后端字体接口。
- 字号：`uiFontSize` 写 `--font-size`（`body` 基准）；对多数 `px` 写死的组件字号不强行缩放，保持既有设计体系。

## 6. 侧栏位置

```css
html[data-sidebar-position="right"] .app { grid-template-columns: 1fr var(--sidebar-w); }
html[data-sidebar-position="right"] .sidebar {
  grid-column: 2; grid-row: 1;
  border-right: none; border-left: 1px solid var(--border);
}
html[data-sidebar-position="right"] .workspace { grid-column: 1; grid-row: 1; }
html[data-sidebar-position="right"] .sidebar-top-chrome { margin: 0 0 0 -1px; }
```
- 平台约束：macOS 红绿灯（`sidebar--mac` 将 `WinControls` 放在 `.sidebar-top-chrome`）必须位于窗口左上，符合系统规范 → macOS 下「右侧」选项禁用并提示「macOS 需保持左上角窗口控制」；Windows/Linux/Web 正常生效。
- `Sidebar.tsx` 的 logo 拖拽区、`WinControls`、右键菜单逻辑与 DOM 顺序无关，无需改逻辑；仅需核对 `sidebar--win` 顶条 `margin/calc` 与圆角。

## 7. 窗口材质与半透明表面

1. **材质令牌（tokens.css）**：先抽「实色」变量，再允许材质态覆盖：
   ```css
   :root { --bg-solid: #201d1d; --bg-deeper-solid: #1a1717; --surface-solid: #302c2c; --surface-hover-solid: #3a3636; --border-solid: #464343; ... }
   [data-theme="light"] { --bg-solid: #f5f5f7; --bg-deeper-solid: #e8e8ed; --surface-solid: #ffffff; --surface-hover-solid: #f0f0f2; --border-solid: #d2d2d7; ... }
   :root { --bg: var(--bg-solid); --bg-deeper: var(--bg-deeper-solid); --surface: var(--surface-solid); --surface-hover: var(--surface-hover-solid); --border: var(--border-solid); ... }
   ```
   材质态下按**层次化透明度**覆盖（避免整窗一片糊，保留层次与可读性）：
   ```css
   html[data-window-material]:not([data-window-material="none"]) {
     --bg: color-mix(in srgb, var(--bg-solid) var(--material-alpha), transparent);
     --bg-deeper: color-mix(in srgb, var(--bg-deeper-solid) calc(var(--material-alpha) - 8%), transparent);
     --surface: color-mix(in srgb, var(--surface-solid) calc(var(--material-alpha) + 8%), transparent);
     --surface-hover: color-mix(in srgb, var(--surface-hover-solid) calc(var(--material-alpha) + 10%), transparent);
     --border: color-mix(in srgb, var(--border-solid) 72%, transparent);
     --border-hairline: color-mix(in srgb, #fff 7%, transparent);   /* 暗色发丝高光 */
   }
   [data-theme="light"][data-window-material]:not([data-window-material="none"]) {
     --border-hairline: color-mix(in srgb, #000 6%, transparent);
   }
   html[data-window-material]:not([data-window-material="none"]) body { background: transparent; }
   ```
   - 三档透明度：壳层 chrome（sidebar/topbar/statusbar）跟随 `--bg-deeper`（更通透）；内容表面 `--surface` 略实；浮层/设置弹窗/下拉/菜单保持 ≥92% 实度保证可读。代码编辑区、终端背景保持高不透明度（≥92%），不因材质影响语法高亮对比。
   - 全仓 330 处 `var(--bg)` + 669 处 `var(--surface*)` 自动变半透明；再对写死深色的壳层（`.app`、`.sidebar`、`.topbar`、`.sidebar-top-chrome`、`.workspace`、`.status-bar`、`.settings-nav`、`subwindow` 面板、dockview 标签栏）逐一审计替换为 token。
   - `--material-alpha` 由 `windowMaterialOpacity` 写入（50–100%），默认 80%。

2. **透明窗口前提（Tauri）**：
   - `src-tauri/tauri.conf.json` 与 `tauri.windows.conf.json`：main 窗口 `"transparent": true`，去掉不透明 `backgroundColor`（或改为 `[0,0,0,0]`）。
   - `workspace_window.rs` / `module_window.rs` 建窗增加 `.transparent(true)`，移除 `set_background_color(Some(Color(14,20,25,255)))` / `Color(26,23,23,255)` 等固定深色调用（涉及 `show_splash_window`、`expand_main_window`、`create_main_window`、`open_workspace_window`、模块窗创建）；启动 Splash 由 `SplashScreen` 自身 CSS 铺满不透明背景（需核对 `SplashScreen`/`index.html` 的 boot splash 样式），避免透出桌面。
   - 不改 `quick_launcher.rs`（独立浮窗保持自身实色风格）。
   - 默认 `windowMaterial: "none"` 时 `body/.app` 全部用不透明 `--*-solid`，视觉与现在完全一致。

3. **Rust 桥接命令（`src-tauri/src/commands/appearance.rs`）**：
   - 依赖：`src-tauri/Cargo.toml` 增加 `window-vibrancy = "0.6"`（Cargo.lock 已有 0.6.0）；系统版本检测用现有 `winreg` 读 `HKLM\SOFTWARE\Microsoft\Windows NT\CurrentVersion` 的 `CurrentBuildNumber`/`UBR`。
   - 为什么直接依赖 `window-vibrancy` 而不用 `window.set_effects`：Tauri 2.11 的 Windows 实现里 `clear_effects` 漏了 `clear_tabbed`，且 `window-vibrancy` 可直接传 `dark: Option<bool>` 并显式 clear 全部效果，API 与版本均已锁定。
   - 类型（specta 导出）：
     ```rust
     #[derive(Serialize, Type)]
     pub struct WindowMaterialCapabilities {
       pub os: String,                 // "windows" | "macos" | "linux"
       pub build: Option<u32>,         // Windows build number
       pub supported: Vec<String>,     // ["none","mica","mica-alt","acrylic","blur"] 子集
       pub notes: Option<String>,      // 例如 Win10 亚克力性能提示
     }
     #[derive(Serialize, Type)]
     pub struct AppliedWindowMaterial { pub applied: String, pub fallback_reason: Option<String> }
     ```
     命令：
     - `appearance_window_capabilities() -> Result<WindowMaterialCapabilities, OmniError>`
     - `appearance_apply_window_material(material: String, dark: bool) -> Result<AppliedWindowMaterial, OmniError>`：遍历 `app.webview_windows()`，只处理 `main`、`workspace-window-*`、`module-window-*`（跳过 `quick-launcher`、splash）。
   - 平台实现矩阵：
     | material | Windows 10 1809+（build < 22000） | Windows 11 21H2（22000–22620） | Windows 11 22H2+（≥22621） | macOS | Linux |
     |---|---|---|---|---|---|
     | none | 清空全部效果 | 清空 | 清空 | clear_vibrancy | 无操作返回 none |
     | mica | 不支持 | 实验：`DWMWA_MICA_EFFECT`（标 warning） | `DWMSBT_MAINWINDOW` ✅ | `UnderWindowBackground` ✅（Vibrancy） | ✗ |
     | mica-alt | 不支持 | 不支持 | `DWMSBT_TABBEDWINDOW` ✅ | `Sidebar` | ✗ |
     | acrylic | `ACCENT_ENABLE_ACRYLICBLURBEHIND`（可用但拖动缩放可能卡顿，UI 附注） | 同左（附注） | `DWMSBT_TRANSIENTWINDOW` 原生 ✅ | `HudWindow` | ✗ |
     | blur | `ACCENT_ENABLE_BLURBEHIND` ✅ | ✅ | ✅ | `UnderWindowBackground` | ✗ |
     - Windows 统一先 clear：`clear_blur → clear_acrylic → clear_mica → clear_tabbed`，再 apply；`dark` 传给 `apply_mica(hwnd, Some(dark))` / `apply_tabbed(hwnd, Some(dark))`；acrylic Win10 分支附带主题色 tint（按 dark 取 `#201d1d` / `#f5f5f7` 低 alpha）。
     - macOS：`apply_vibrancy(window, material, Some(Active), None)`；`none` 时 `clear_vibrancy`。
     - 失败时返回 `AppliedWindowMaterial { applied: "none", fallback_reason: Some("...") }`，不抛错导致前端异常。
   - 注册：`lib.rs` 的 `collect_commands!` 与 `generate_handler!` 双清单加入两命令；`crates/omnipanel-server/src/system_cmds.rs`（及 server 命令清单）加降级版（`supported: []`、applied none）；跑 `npm run gen:bindings`、`npm run check:ipc-registry`。

4. **前端运行时（lib/appearanceRuntime.ts + stores/appearanceRuntimeStore.ts）**：
   - 非持久状态 `{ capabilities, effectiveMaterial, fallbackReason, applying }`，放独立小 store（不混进 settingsStore）。
   - 启动：`initAppearanceRuntime()` 探测 capabilities → 若持久化 `windowMaterial !== "none"` 且受支持 → 调 `appearance_apply_window_material(material, resolved==="dark")` → 成功后把 `effectiveMaterial` 写入 `html[data-window-material]`；不支持/失败 → 写入 `none`，状态记录原因供 UI 展示。
   - 订阅 settingsStore：`windowMaterial` / `resolved` / `windowMaterialOpacity` 变化 → 防抖重应用（材质切换不重建窗口，直接 clear + apply）；`effectiveMaterial` 只由成功结果写入，避免「效果失败但 CSS 已透明导致文字看不清」。
   - 跨窗口：主窗广播 `windowMaterial` 进 `appearanceSync` 快照；子窗收到后由本地 runtime 调同一命令（幂等，作用于所有窗口）；新开工作区窗/模块窗 boot 完成时也调用一次，保证新窗材质一致。
   - Web / 非 Tauri：`effectiveMaterial = "none"`，不调用命令，UI 材质组显示「仅桌面端支持」。

## 8. 强调色与主题补齐

- 预设从 5 扩到 8：`blue #007aff`、`green #30d158`、`orange #ff9f0a`、`red #ff3b30`、`purple #bf5af2`、`teal #30b0c7`、`pink #ff375f`、`amber #ffcc00`；`custom` 用 `<input type="color">` + hex 文本框。
- `buildAccentPalette(hex)`：由主色计算 hover（明度 -12%）、active（-24%）、soft（alpha 0.12/0.10）；预设保留显式值保持观感一致。
- 修死角：
  - `tokens.css`：`--border-focus: var(--accent)`。
  - 替换 CSS/TSX 中 38 处 `#007aff` 硬编码为 `var(--accent)` 或语义 token。
  - 主题包锁定：`data-plugin-theme="1"` 时强调色选择器禁用并展示说明（「当前主题包接管配色」+ 跳转插件中心按钮），不再静默无效；主题包卸载后 `reapplyDocumentAccentColor` 恢复用户选择。
- 原生体验：
  - 浅色主题下 Splash / 启动窗口底色随主题（早期脚本 + 透明窗口 + CSS 背景解决，不再强制深色）。
  - `appearance_apply_window_material` 同步 `window.set_theme(Some(Theme::Dark/Light))`（Windows 原生菜单/滚动条/输入法候选框跟随明暗）。

## 9. 视觉与交互品质：高级、优雅的外观页与最终效果

### 9.1 设计原则

- **所见即所得**：外观页顶部是一条 mini App 窗口预览台（Live Preview Stage），把主题、强调色、字体、细粒度密度、侧栏位置、材质/透明度同时呈现在一个有真实内容的界面缩略体里；任何调项即时反映在 Stage 与整个应用。
- **克制的高级感**：不靠渐变/发光堆砌，而靠精确的层级（表面 3 阶 + 发丝描边 + 克制的阴影）、统一圆角/间距节奏、高质量字体样张和顺滑微动效。
- **双主题同等打磨**：浅色不是深色的简单反色——强调色 soft、边框发丝、材质表面 alpha、焦点环与阴影在浅/深两套下分别校准，对比度满足 WCAG AA。
- **不破坏既有规范**：设置页仍复用 `SubWindow`、`setting-row`、`SettingSelect`/`Select`/`Toggle`/`FontFamilySelect` 与 `WorkbenchActionButton` 规范；新增控件只做外观页局部增强，不引入实心蓝块或新页头。

### 9.2 外观页线框

```
┌─ 外观 ─────────────────────────────── 恢复默认外观 ┐
│  ┌────────────── Live Preview Stage ─────────────┐ │
│  │  [迷你桌面背景（渐变/壁纸感）]                    │ │
│  │   ┌─ 迷你窗口（实时应用主题/材质/透明度）────────┐ │ │
│  │   │ 侧栏 │ 顶栏 + 工具条 + 强调色主按钮 + 输入框  │ │ │
│  │   │ 迷你表格 2 行 / 正文与代码字体样句          │ │ │
│  │   └──────────────────────────────────────────┘ │ │
│  │  当前：浅色 · 蓝 · 标准 100% · 等宽 Maple · 云母  │ │
│  └────────────────────────────────────────────────┘ │
│  ┌ 主题与配色 ───────────────────────────────────┐   │
│  │ 主题   [ 跟随系统 | 浅色 | 深色 ] 滑动分段器     │   │
│  │ 强调色 ● ● ● ● ● ● ● ●  ＋自定义（色板+hex）    │   │
│  └───────────────────────────────────────────────┘   │
│  ┌ 字体 ─────────────────────────────────────────┐   │
│  │ 标准字体 [字体名 ▾]   标准字号 [12 13 14 15]     │   │
│  │ 等宽字体 [字体名 ▾]                             │   │
│  │ 样张卡：界面正文 / 代码样例 / 数字 0123456789    │   │
│  │ 分场景：终端 [跟随等宽|自定义] … 代码编辑器 …    │   │
│  │        数据表格 … AI 与文档正文 …（折叠明细）     │   │
│  └───────────────────────────────────────────────┘   │
│  ┌ 布局与密度 ───────────────────────────────────┐   │
│  │ 界面密度 [紧凑|标准|舒适]  按住对照标准  重置    │   │
│  │ 密度系数 ━━━━●━━━━━━ 100%   (− + 步进 2%)      │   │
│  │ 实时样品条：输入框 按钮 菜单项 表格行           │   │
│  │ ▸ 分区域微调（导航与侧栏 / 控件与表单 /         │   │
│  │   列表与表格 / 内容与面板，各自滑块 + 重置）     │   │
│  │ 界面缩放 [− 100% +]（从常规页迁入）              │   │
│  │ 侧栏位置 [左侧 | 右侧]（带迷你侧栏图标）         │   │
│  └───────────────────────────────────────────────┘   │
│  ┌ 窗口材质 ─────────────────────────────────────┐   │
│  │ [不透明] [云母] [云母 Alt] [亚克力] [模糊]      │   │
│  │  每张卡片：桌面背景上的迷你窗口效果示意 + 名称   │   │
│  │ 材质不透明度 ━━━━●━━ 80%   （仅非不透明可用）  │   │
│  │ 系统能力说明 / 降级提示条                       │   │
│  └───────────────────────────────────────────────┘   │
│  ┌ 动效 ─────────────────────────────────────────┐   │
│  │ 动效强度 [完整 | 精简 | 关闭]                   │   │
│  └───────────────────────────────────────────────┘   │
└──────────────────────────────────────────────────────┘
```

### 9.3 控件质感与微交互

- **滑动分段器（Segmented Control）**：主题 / 密度预设 / 侧栏位置 / 动效强度共用；圆角容器 + 内部滑块 180ms `cubic-bezier(0.2,0,0,1)` 平移，选中文字加粗、未选项 muted，键盘方向键可切换。
- **密度刻度尺滑块**：轨道带 80%/90%/100%/110%/120% 刻度与三档预设锚点，滑块上方悬浮百分比气泡；拖动/方向键以 2% 步进；松开落点吸附；旁边「− / +」微调按钮与「重置」图标；「按住对照标准」按下时 Stage 与全局暂以标准密度渲染（视觉上即时对照）、松手恢复。
- **分区微调折叠面板**：默认收起（避免外观页臃肿），展开后 4 行滑块（每行：名称 + 图标、当前 %、滑块、重置），顶部提示「分区域系数 × 主系数 = 最终密度」；折叠动画 160ms。
- **强调色板**：8 个 26px 圆形色点（选中态：外圈描边 + 对勾 + 轻微放大）；末尾「＋」自定义按钮打开 popover：大色盘 `<input type="color">` + hex 输入 + 最近使用 3 色；主题包锁定时色板整体半透明禁用 + 锁定说明。
- **字体样张卡**：实时以当前标准字体渲染「界面正文 · Aa 0123456789 · 中文排版测试」，等宽行以当前等宽字体渲染 `SELECT * FROM users; // 代码样张`；`FontFamilySelect` 下拉选项本身用对应字体预览（已有 `labelStyle` 能力）。
- **材质卡片**：5 张横向卡片，每张是一幅「桌面渐变背景 + 迷你窗口」缩略图（不透明=实色，云母/云母 Alt/亚克力/模糊用 CSS `backdrop-filter` + 层次透明模拟示意），选中态有强调色描边；能力不支持的卡片灰显并带 tooltip 原因；切换立即作用于真实窗口。
- **视觉状态**：所有可交互控件有 hover / active / focus-visible（2px 强调色 focus ring，offset 2px）/ disabled 四态；切换选中不产生布局跳动（固定最小高度与宽度）；加载字体列表时用骨架/占位不抖动。
- **即时反馈**：页头右侧显示轻型「已即时生效」状态点（修改时闪烁一次），无需保存按钮；每分组标题右侧提供轻量「重置」文字按钮；页头提供「恢复默认外观」二次确认（inline confirm，不弹系统框）。

### 9.4 最终效果的美学细则（全局）

- **表面与层级 token**（tokens.css 新增，浅/深分别校准）：
  - `--shadow-sm`（卡片/下拉）、`--shadow-md`（浮窗/设置弹窗）、`--shadow-lg`（模态）；浅色主题用低 alpha 中性阴影，深色主题用纯黑 + 发丝高光描边。
  - `--border-hairline`：1px 半透明内描边，材质模式下叠加在面板/弹窗边缘，提升玻璃质感而无需模糊滤镜。
  - `--focus-ring: color-mix(in srgb, var(--accent) 55%, transparent)`，统一焦点视觉并跟随强调色。
  - `--selection-bg: color-mix(in srgb, var(--accent) 26%, transparent)`，文本选区与强调色一致。
- **材质层次**：chrome（更通透）→ 内容表面（适中）→ 浮层/弹窗/菜单（更实）三档递进；代码/终端区域保持 ≥92% 实度；材质开启时壳层加发丝高光边与轻阴影，避免「一层灰膜」的廉价感。
- **侧栏右侧**：分隔线、内边距、logo 顶条镜像对称；图标与计数不偏移。
- **排版**：默认栈优先顺序含 `"Maple Mono NF CN", system-ui, -apple-system, "Segoe UI", "PingFang SC", "Microsoft YaHei UI", "Noto Sans CJK SC"`；数字/表格列使用 `font-variant-numeric: tabular-nums`（数据表格与设置数值）。
- **动效**：设置类即时生效的间距/尺寸不加全局 layout 过渡（防抖动）；控件滑块/折叠/弹层 160–200ms；`html[data-motion="off"]` 关闭非必要动画，`html[data-motion="reduced"]` 缩短到 80ms 并去除位移动画；同时尊重系统 `prefers-reduced-motion`。
- **可选加分项（P2，不阻塞主线）**：内置 4 套「外观方案」快捷卡片（默认 / 云母通透 / 极简浅色 / 暖黑专注），一键组合 theme+accent+font+density+material，应用后仍可继续微调。

## 10. 设置界面信息架构与模块拆分

`SettingsPanel.tsx` 仅保留 `{activeSection === "appearance" && <AppearanceSection />}`，其余抽到 `modules/settings/AppearanceSection.tsx`：

```
modules/settings/AppearanceSection.tsx
modules/settings/appearance/
  ├─ AppearancePreviewStage.tsx     # 实时预览台（迷你窗口 + 桌面背景 + 当前摘要）
  ├─ ThemeAccentGroup.tsx           # 主题分段器 + 强调色板/自定义 popover
  ├─ FontGroup.tsx                  # 标准字体/字号、等宽字体、样张卡、分场景字体
  ├─ DensityGroup.tsx               # 预设 + 刻度尺滑块 + 分区微调 + 样品条 + 缩放 + 侧栏位置
  ├─ MaterialGroup.tsx              # 材质卡片 + 不透明度 + 能力说明/降级
  └─ MotionGroup.tsx                # 动效强度
components/settings/
  ├─ SegmentedControl.tsx           # 通用滑动分段器（含键盘/ARIA）
  ├─ DensityRulerSlider.tsx         # 带刻度/锚点/气泡的滑块
  ├─ AccentPicker.tsx               # 8 预设 + 自定义 popover
  ├─ MaterialPicker.tsx             # 材质卡片组
  └─ FontSceneEditor.tsx            # 场景字体行
```

- 视觉沿用既有设置页 `settings-section` + `setting-row` 骨架，但在外观页升级为分组卡片（`appearance-card`：hairline 边框 + `--shadow-sm` + `--panel-pad` 内边距），不新造页头、不使用实心蓝块。
- 所有新增文案进 `i18n/locales/{zh-CN,en-US}/settings.ts` 的 `settings.appearance.*`，同时把现在硬编码的中文（主题/强调色/界面密度/侧栏位置/详情面板说明）一并接入 `t()`。

## 11. 启动防闪烁与跨窗口同步

- `frontend/index.html` 的 `<head>` 增加内联脚本（无依赖、try/catch 包裹）：
  1. 读取 `localStorage["omnipanel-settings"]` → `state`；
  2. 解析主题：`state.theme === "system"` 用 `matchMedia("(prefers-color-scheme: dark)")`；
  3. 预置 `html[data-theme]`、`[data-density]`、`[data-sidebar-position]`、`[data-motion]` 与 `--font-ui/--font-mono-stack/--font-reading/--font-data-grid/--font-size`、`--material-alpha` 与 5 个密度因子变量（含预设到系数的内联查表）；
  4. 材质属性 `data-window-material` 留到 runtime 确认后再写（避免不支持环境先透明）。
- `appearanceSync.ts`：
  - `AppearanceSnapshot` 增加 `sidebarPosition`、字体字段、终端/代码字体模式、`densityScale`、`densityRegions`、`windowMaterial`、`windowMaterialOpacity`、`motionLevel`、`customAccentHex`；
  - `isAppearanceSnapshot` 新字段全部可选校验；
  - `applyAppearanceSnapshot` 通过 store action 应用（保证触发 `applyAppearanceToDocument` 与 runtime 订阅）；
  - `initAppearanceSyncPublisher` 的变更比较补上新字段。
- 子窗口启动：`WorkspaceWindowRoot` / `ModuleWindowRoot` / `QuickLauncherRoot` 已在 `initSettings()` / subscriber 中走同一 store；补充 `initAppearanceRuntime()` 调用即可。

## 12. 兼容与风险

| 风险 | 说明 | 应对 |
|---|---|---|
| 透明窗口副作用 | `transparent: true` 始终开启后，WebView2 在透明表面可能关闭次像素抗锯齿，默认不透明模式视觉可能细微变化 | 默认材质 `none` 时 `body/.app` 用实色背景遮住；本机逐屏对比文字清晰度与边框；必要时仅材质激活时 `html[data-window-material] body { background: transparent }` |
| Windows 10 亚克力性能 | window-vibrancy 文档注明 Win10 1903+ / Win11 22000 的 SWCA 亚克力拖动/缩放会卡顿 | Win11 22H2+ 走 DWM 原生 backdrop（流畅）；Win10 选项附警告文案，默认推荐云母/模糊 |
| 全屏/最大化与圆角 | 无边框透明窗在 Win11 的圆角/阴影、全屏行为 | 本机验证最大化/还原/多屏 DPI/任务栏吸附；必要时保留 `decorations:false` + CSS 边框与发丝高光 |
| 细粒度密度边界值 | 0.80 极紧凑或 1.20 极宽松下，个别固定宽高元素可能截断或换行 | 图标/关闭按钮/开关等关键小件不参与缩放或设 min 尺寸；巡检 0.80/0.88/1.00/1.10/1.20 + 区域极值组合截图；逐项补 `min-width/min-height`、文本省略兜底 |
| 密度改动面大 | 模块 CSS 大量写死 px | 分 A/B/C 三阶段，先主壳与工作台组件；每阶段跑截图对比与 `tsc -b` |
| 主题包与强调色优先级 | `data-plugin-theme=1` 会禁用用户强调色 | UI 明确禁用+说明；主题包切回默认后自动恢复 |
| 字体不存在/缺字 | 用户卸载了保存的字体 | `buildStack` 永远拼接默认回退栈；`FontFamilySelect` 当前值不存在时仍展示并可重选 |
| 跨窗口版本不一致 | 子窗收到缺字段的旧快照 | validator 对新增字段可选，缺失保留本地值 |
| `window-vibrancy` 依赖 | 当前是 Tauri 传递依赖，直接加为 `src-tauri` 依赖 | 版本锁定 `0.6` 与 Cargo.lock 一致，不引入新下载；`cargo check --workspace` 验证 |

## 13. 关键文件清单

- 前端新增：`frontend/src/lib/appearanceApply.ts`、`lib/densityTokens.ts`、`lib/appearanceRuntime.ts`、`stores/appearanceRuntimeStore.ts`、`modules/settings/AppearanceSection.tsx`、`modules/settings/appearance/*`、`components/settings/{SegmentedControl,DensityRulerSlider,AccentPicker,MaterialPicker,FontSceneEditor}.tsx` 及对应 `*.test.ts(x)`。
- 前端修改：`stores/settingsStore.ts`、`lib/appearanceSync.ts`、`modules/settings/SettingsPanel.tsx`、`styles/tokens.css`、`styles/global.css`、`styles/subwindow.css`、`styles/workbench.css`、`components/shell/chrome-flush.css`、`components/ui/module-sidebar/module-sidebar.css`、`components/ui/sidebar-tree/sidebar-tree.css`、`components/workspace/moduleWorkspaceLayout.css`、字体消费点（`hooks/useTerminal.ts`、`modules/docker/hooks/*`、`components/ui/content/CodeEditor.tsx`、`modules/database/sql/*`、`modules/database/sqlEditor/editor/Editor.tsx`、`LogViewer.tsx`、AI/知识库正文样式）、`lib/pluginTheme.ts`（锁提示状态）、`index.html`、`i18n/locales/{zh-CN,en-US}/settings.ts`、`ipc/bindings.ts`（生成）。
- 后端新增/修改：`src-tauri/src/commands/appearance.rs`（新）、`src-tauri/Cargo.toml`、`src-tauri/src/lib.rs`、`src-tauri/tauri.conf.json`、`src-tauri/tauri.windows.conf.json`、`src-tauri/src/commands/workspace_window.rs`、`src-tauri/src/commands/module_window.rs`、`crates/omnipanel-server/src/system_cmds.rs`（及 server 命令注册）。