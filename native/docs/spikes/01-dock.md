# Spike 01：Dock 多标签拖拽 / 分割 / 关闭

- **日期**：2026-12-17
- **状态**：结论已定，P2 落地
- **调研对象**：`gpui-kit = 1.0.0` → `gpui-component 1.0.0::dock` + `gpui-base 1.0.0::dock`（二者均已在本机依赖树中）

## 问题

下一代 OmniPanel 需要一个支持多标签、左右/下停靠、拖拽重排、分割、关闭、布局持久化的 Dock 引擎。要判断是复用 gpui-component 的 Dock，还是自研。

## 证据（源码核对）

`gpui-base-1.0.0/src/dock/` 已提供完整的行为层，`gpui-component-1.0.0/src/dock/` 只做皮肤（`DockSkin`）：

| 能力 | 实现位置 | 结论 |
|---|---|---|
| 停靠区主容器 | `gpui_base::dock::DockArea`（`new(id, version, window, cx).with_renderer(DockSkin::new(cx))`） | 可直接作为工作区根布局 |
| 面板协议 | `Panel` trait（`panel_name` 稳定标识、`visible/closable/zoomable`、`set_active/set_zoomed`、`on_added_to/on_removed`、`dump -> PanelState`） | 每个模块实现一个 Panel 适配器即可 |
| 中心/左/右/下停靠 | `DockArea::set_center / set_dock / remove_dock / toggle_dock / dock_size`，`DockPlacement` | 原生支持四向停靠与折叠 |
| 标签组与切换 | `TabGroup`、`add_panel/add_panel_view`、`select_panel`、`move_panel` | 多标签 + 拖动换组可用 |
| 分割与尺寸 | `split_at`、`set_split_sizes`、`ResizableState`，水平/垂直 `h_resizable/v_resizable` | 任意嵌套分割，尺寸持久化 |
| 拖拽放置 | `DragPanel` / `DropTarget` / `DropIndicator` / `DropPlaceholderBounds`，`Placement`（上/下/左/右/中） | 拖拽重排、拖到边缘分屏、拖到同组变标签 |
| 关闭与缩放 | `PanelEvent::ZoomIn/ZoomOut`、`set_zoomed_in/out`、`closable` 许可、最后一组拒绝关闭 | 行为闭环 |
| 布局持久化 | `DockAreaState`（版本 + center + left/right/bottom dock）、`PanelState::{Stack, Tabs, Panel(info)}`，`dump()` / `load()`，`serde` 序列化到 JSON | 可直接写入设置存储 |

## 成本与风险

1. `gpui_kit::init(cx)` 必须调用（会初始化 Dock/Theme/Popover 等全局状态），应用已满足。
2. 面板皮肤依赖 `gpui-kit-assets` 图标；壳已启用 `gpui-kit` 默认特性（含 `assets`），无新增依赖。
3. `PanelView::as_any` 说明上层皮肤不能从父 trait object 反推具体类型，必须在 `PanelRegistry` 里按 `panel_name` 重建实体 —— 我们本来就需要按模块 id 惰性重建。
4. omni 当前是单终端 + 侧栏布局，P2 才需要真正切换成 Dock；现在不急着替换现有 `tab_bar_row`。

## 结论

- **不自研 Dock 引擎**。P2 的「竖切一」以 `DockArea + DockSkin` 作为工作区根布局。
- 在 `omnipanel-ui` 中新增一个薄封装（`DockHost`），只负责：初始化 `PanelRegistry`、`DockAreaState` 读写 JSON、为模块注册 `Panel` 适配器；业务状态不进入 Dock 层。
- 终端模块作为第一个 `Panel` 实现（`panel_name = "terminal"`），保持模块内 `TerminalView` 不变。
- 验收点：拖拽标签换组、拖到边缘分屏、关闭最后一个面板被拒绝、重启恢复布局。

## 后续

P2 第一阶段落地 `DockHost` + 终端 Panel 适配器；现有自定义 Tab 条保留作为无 Dock 的轻量模式（或由 DockSkin 接管后移除）。