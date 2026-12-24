# P1 Spike 结论索引（2026-12-17）

P1 要求的 5 个技术 spike 书面结论。所有测量均在本机（Windows 11，rustc 1.99.1，release/`-O`）完成，复现脚本位于 `native/scripts/spikes/`。

| # | Spike | 结论摘要 | 文档 |
|---|---|---|---|
| 1 | Dock 多标签拖拽/分割/关闭 | **直接采用 `gpui-base::dock` + `gpui-component::dock::DockSkin`**，不自研停靠引擎；P2 为各模块实现 `Panel` trait + `PanelRegistry` | [01-dock.md](01-dock.md) |
| 2 | 10 万行虚拟表格 | 10 万行 × 8 列字符串约 **31 MB**（325 B/行），构建 81 ms；可见窗口 26 行取单元格 16 µs/帧；全表扫描 4.7 ms、排序 7.7 ms。`gpui-component::table` 已基于 `uniform_list` 虚拟化。**P2 将 `QueryDelegate` 单元格改为 `SharedString`，并保持分页加载** | [02-virtual-table-100k.md](02-virtual-table-100k.md) |
| 3 | SQL / 代码编辑器 | 现有 `Input` 可用但**语法高亮特性未启用**（`syntect` / `tree-sitter` 均未开）；syntect 后端自带 64 KB 同步阈值 + 150 ms 防抖。**P2 启用 `syntect` 特性，SQL 编辑器复用 `Input`，大文本走后台高亮 + 虚拟化只读回退** | [03-sql-editor.md](03-sql-editor.md) |
| 4 | Windows 中文 IME | GPUI Windows 平台层**已实现完整 IME 管线**（`WM_IME_STARTCOMPOSITION/COMPOSITION`、`ImmSetCompositionWindow`、`GCS_RESULTSTR/GCS_COMPSTR`），输入框走 `EntityInputHandler`；**TerminalView 当前未实现 `EntityInputHandler`，中文输入法无法进终端**。P2 需为终端加 IME 组合态桥接（隐藏 Input 或自实现 handler）并定位候选窗到光标 | [04-windows-ime.md](04-windows-ime.md) |
| 5 | Markdown 流式渲染 | 原型在 68.9 KB / 1000 块文档上：48 B 分片全量重解析 85–104 ms vs 增量 0.31–0.50 ms（**207×**）；512 B 分片 8.4–9.5 ms vs 0.26–0.38 ms（**22–37×**）；7 B 碎片流式结果与整篇解析 **1000 块完全一致**。**采用块级增量：代码围栏外空行提交稳定块，仅重解析尾块** | [05-markdown-stream.md](05-markdown-stream.md) |

## 复现命令

```powershell
# Spike 2：100k 行表格内存/耗时
rustc -O native/scripts/spikes/spike_100k_table.rs -o $env:TEMP\spike_100k_table.exe; & $env:TEMP\spike_100k_table.exe

# Spike 5：Markdown 流式增量 vs 全量
rustc -O native/scripts/spikes/spike_markdown_stream.rs -o $env:TEMP\spike_markdown_stream.exe; & $env:TEMP\spike_markdown_stream.exe
```