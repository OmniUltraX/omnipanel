# Spike 04：Windows 中文 IME（输入框与终端两个场景）

- **日期**：2026-12-17
- **状态**：平台层源码核对完成；终端侧缺口已确认，方案已定

## 问题

需要验证 Windows 中文输入法（微软拼音等）在 GPUI 原生应用中的两个场景：① 普通输入框；② 终端。确认平台层是否支持组合态（composition），以及当前 OmniPanel 代码缺什么。

## 平台层证据（`gpui-pre-windows 0.3.12` / `gpui 0.3.0`）

`gpui-pre-windows-0.3.12/src/events.rs` 已实现完整 Windows IME 管线：

- 消息分发：`WM_IME_STARTCOMPOSITION => handle_ime_position`、`WM_IME_COMPOSITION => handle_ime_composition(handle, lparam)`；
- 定位：调用 `ImmSetCompositionWindow` / `ImmSetCandidateWindow` 把组合窗/候选窗放到光标附近；
- 组合文本：`lparam & GCS_RESULTSTR` 读取上屏结果 → `input_handler.replace_text_in_range(None, ...)`；`lparam & GCS_COMPSTR` 读取预编辑串与光标位置（`GCS_CURSORPOS`/`GCS_COMPATTR`）→ `replace_and_mark_text_in_range(None, text, caret)`；`lparam == 0`（日文 IME 无组合串）→ 清空选区；
- 输入处理器绑定：`Window::handle_input` 注册 `PlatformInputHandler`，把事件转发给实现 `gpui::EntityInputHandler` 的焦点实体；`window.rs` 里通过 `platform_window.update_ime_position(bounds)` 更新组合窗位置（`window.rs:7692`）。

输入框侧：`gpui-base/src/input/` 的编辑器实体已实现 `EntityInputHandler`（组合态替换/标记/取消标记），`gpui-component` 的 `Input` 在其上。测试套件也包含 `input/composition` 用例（0.9.1 源码包里可见）。

## 现状核对：终端

`omnipanel-mod-terminal/src/keys.rs` 注释明确写道：

> `key_char` ... IME composition is not handled here.

搜索 `terminal` 模块全部源码，**没有 `EntityInputHandler` 实现，也没有 composition 状态处理**；`TerminalView` 只靠 `on_key_down` + `encode_keystroke` 把按键直接编码成 PTY 字节。因此在当前 `TerminalView` 聚焦时，中文输入法的组合态/上屏字符不会被送入终端（输入法上屏走的是 `replace_text_in_range` 而非普通按键事件）。

## 影响

- 用户无法在终端里输入中文路径、中文参数或粘贴中文提示词（AI 侧输入框不受影响）。
- 快捷键字母（Ctrl+C 等）在 IME 组合态下应由平台/系统处理，需避免把组合态按键误发 PTY。

## 方案（P2）

1. **终端 IME 桥接（推荐）**：给 `TerminalView`（或一个包在终端输入层的实体）实现 `gpui::EntityInputHandler`：
   - `replace_text_in_range`：把上屏文本（UTF-8）经现有输入通道写入 PTY；
   - `replace_and_mark_text_in_range`：在当前行末尾维护一个组合态预览串（类似现有 `typed_line` 预览，但只渲染不发送），并调用 `window.update_ime_position`/光标 bounds 让候选窗跟随终端光标；
   - `unmark_text` / 组合取消：丢弃预览串；
   - 组合态期间拦截终端 `on_key_down`，避免重复输入。
   参考实现可复用 `gpui-base::input` 的 `EntityInputHandler` 实现思路（组合态只影响 `Text` 暂存，提交时产出 diff）。
2. **备选方案（过渡）**：终端工具栏聚焦时挂一个不可见的 `gpui-component::Input` 作为 IME 代理，把 `replace_text_in_range` 的提交文本转发给 PTY。实现快，但候选窗定位与焦点切换需要额外处理，只作 fallback。
3. 输入框类（搜索、设置、命令面板、AI 输入）统一使用 `gpui-component::Input` 或我们的 `CommandPalette`/搜索控件（后者渲染静态文本，若接收真实输入需绑定 `Input` 实体），直接享受平台 IME 能力。

## 验证清单（P2）

- [ ] 微软拼音在设置输入框输入「终端」能出组合下划线、候选窗跟随光标、回车/空格上屏正确；
- [ ] 终端聚焦时同样输入「终端」，组合串显示在终端行内预览，上屏后写入 PTY 且 PowerShell 能正确接收 UTF-8；
- [ ] 组合态中按 Esc 取消，不向 PTY 发送任何字节；
- [ ] 组合态中按 Ctrl+C 不误发中断，取消组合后才正常；
- [ ] 英文键盘/Shift 大写/AltGr 字符回归不受影响。

## 结论

- Windows 中文 IME 的**平台能力已具备**（GPUI Windows 层 + gpui-base input）；
- 输入框场景可直接复用 `gpui-component::Input`；
- **终端场景是明确缺口**，P2 必须为 `TerminalView` 增加 `EntityInputHandler` 组合态桥接并配合 IME 光标定位；不能依赖当前 `on_key_down` 编码路径。