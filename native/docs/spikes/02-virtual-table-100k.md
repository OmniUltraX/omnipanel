# Spike 02：10 万行虚拟表格滚动与内存

- **日期**：2026-12-17
- **状态**：已实测，结论已定
- **复现脚本**：`native/scripts/spikes/spike_100k_table.rs`（`rustc -O`，计数分配器精确统计堆内存）

## 问题

数据库查询结果可能有 10 万行 × 多列，需要确认：内存是否可接受、可见窗口渲染开销、过滤/排序耗时，以及 `gpui-component::table::DataTable/TableState` 的虚拟化是否够用。

## 实测结果（Windows 11，本机，`-O`）

数据模型：100,000 行 × 8 列 `String`（id / 中文姓名 / email / 状态 / 时间 / 金额 / 分组 / 备注）。

| 指标 | 实测值 |
|---|---|
| 构建 10 万行耗时 | **80.62 ms** |
| 堆内存增量 | **31.01 MB**（325 B/行） |
| 峰值堆（含临时） | 约 31.8 MB |
| 视口 720 px / 行高 28 px → 可见行 | 26 行 |
| 每帧取可见单元格（26×8 = 208 次 `String::clone`，模拟当前 `QueryDelegate::cell()`） | **16.23 µs/帧** |
| 全表逐行 `contains` 过滤扫描（10 次平均） | **4.70 ms/次** |
| 10 万行按金额列排序（索引排序） | **7.69 ms** |
| 全表状态列等值扫描 | **1.33 ms** |
| 释放后残留堆 | 782 KB（无泄漏） |

## 组件能力核对

`gpui-component 1.0.0/src/table/`：

- `TableDelegate` 提供 `columns_count / rows_count / column / render_td / cell_label / perform_sort / fit_column / visible_rows_changed`；
- `TableState` 内部使用 `uniform_list` + `VirtualListScrollHandle`，维护 `visible_range: TableVisibleRange { rows, cols }` 与水平虚拟滚动（`scroll_x..scroll_x+viewport_width`），只渲染可见行列；
- 支持列宽拖拽/双击自适应、固定列/冻结行、多列排序、单元格/行选择、可访问性。

现有 `omnipanel-native/src/table_delegate.rs` 的 `QueryDelegate` 把结果存成 `Vec<Vec<String>>`，`render_td` 与 `cell_label` 每次渲染都 `.cloned()` 一个 `String`。

## 结论

1. **10 万行可放进内存**（约 31 MB / 8 列），但不应作为常态：当前 `TableService` 已有分页（每页 ≤ 500 行），继续保持「默认分页 + 可选全量」。
2. **虚拟化直接复用 `gpui-component::table`**，无需自研。实测可见窗口单帧单元格取数 16 µs，远低于 8 ms 的帧回显预算；10 万行下瓶颈在数据加载与排序（毫秒级），不在渲染。
3. **P2 改进项**：`QueryDelegate` 内部改为 `Vec<Vec<SharedString>>`（`SharedString` 克隆是引用计数，O(1)），`cell_label` 直接返回克隆即可，避免每帧 208 次字符串分配。
4. 若未来遇到 >10 万行或 >16 列，走服务端分页 / 索引窗口，不把全表常驻 UI。
5. 全表过滤 4.7 ms/次意味着输入即时过滤仍可接受（<16 ms 帧）；若要求更严格可加 100 ms 防抖或后台查询（已有 `QueryTaskError`/`spawn_query` 通道）。