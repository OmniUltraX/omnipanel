# 能力规格：window-material

## ADDED Requirements

### Requirement: 窗口材质能力探测
Tauri 后端 SHALL 提供 `appearance_window_capabilities` 命令，返回当前系统/版本支持的材质列表（`none`、`mica`、`mica-alt`、`acrylic`、`blur`）及说明；Web 版 SHALL 返回空支持列表。

#### Scenario: Windows 11 22H2+
- **WHEN** 应用运行在 Windows 11 build ≥ 22621
- **THEN** 支持 `mica`、`mica-alt`、`acrylic`、`blur`

#### Scenario: Windows 10 1809–21H2
- **WHEN** 应用运行在 Windows 10（build 17763–22000）
- **THEN** 仅支持 `blur`、`acrylic`（附性能提示），不支持 `mica`、`mica-alt`；UI 对应选项灰显

### Requirement: 窗口材质应用与清除
系统 SHALL 提供 `appearance_apply_window_material` 命令，对主窗、工作区独立窗与模块窗统一应用或清除材质，并在主题明暗切换时重新应用对应变体（`dark`）。

#### Scenario: 切换材质即时生效
- **WHEN** 用户在设置中选择「亚克力」并随后切回「不透明」
- **THEN** 所有应用窗口先清除旧效果再应用新效果，切回不透明后窗口恢复实色，不残留透明表面

#### Scenario: 应用失败降级
- **WHEN** 系统调用返回不支持或失败
- **THEN** 命令返回 `applied: "none"` 与 `fallback_reason`，前端不写入 `data-window-material` 透明属性，并在设置页展示降级说明

### Requirement: 材质透明度、层次与可读性
系统 SHALL 提供材质不透明度（50–100%）控制 CSS 表面 alpha，并按 chrome（更透）/ 内容表面（适中）/ 浮层弹窗（≥92% 实度）三档层次化透明；代码编辑器与终端区域 SHALL 保持高不透明度以保障对比度；材质态壳层 SHALL 使用发丝高光描边与轻阴影维持层次感。默认材质为 `none` 时界面视觉 SHALL 与现状一致。

#### Scenario: 材质态下阅读正文
- **WHEN** 用户在深色主题启用云母或亚克力并将材质不透明度调至 80%
- **THEN** 侧栏/顶栏比内容表面更通透，弹窗与菜单保持清晰可读，正文与代码对比度不下降，窗口边缘可见 1px 发丝高光描边