# Spike 03：SQL / 代码编辑器（高亮 + 补全 + 大文本性能）

- **日期**：2026-12-17
- **状态**：源码级评估完成，运行时基准待 P2 接入后复测（当前依赖未启用高亮特性）

## 问题

数据库模块的 SQL 编辑器需要：多行文本编辑、SQL 语法高亮、表名/列名补全、大文本（万行级 / 数百 KB）不卡顿。需要决定：自研编辑器、复用 `gpui-component::input`，还是引入外部编辑引擎。

## 现状核对（`gpui-kit 1.0.0` 依赖树）

`cargo tree -p omnipanel-ui -e features` 显示 gpui-component 只开启了默认特性 `gpui-pre`：

| 能力 | 现状 |
|---|---|
| 多行输入 / 选区 / 撤销 / IME 组合 | `gpui-component::input`（基于 `gpui-base::input`，`Rope` 文本模型）已可用 |
| 行内补全 / 代码编辑器模式 | 已有 `EditorState`、补全 API、诊断、折叠、inlay hints、语义 token 等类型（`gpui-base/src/input/`） |
| 语法高亮工厂 | 可用，但 `syntect` 与 `tree-sitter` 特性**均未启用**，`highlighter` 回退为无高亮空工厂 |
| 流式 Markdown 代码块高亮 | 同上，未启用 |

`gpui-component/src/highlighter/syntect_backend.rs` 的关键设计（启用 `syntect` 后）：

- `SYNTAXES: LazyLock<SyntaxSet> = two_face::syntax::extra_newlines` —— 首次高亮才反序列化，注释注明「数十毫秒」，一次性开销；
- `SYNC_PARSE_MAX_BYTES = 64 * 1024`：≤ 64 KB 文档在按键时同步重解析；更大的文档保留旧高亮并做**后台解析**；
- `PARSE_DEBOUNCE = Duration::from_millis(150)`：大文档解析防抖 150 ms；
- 正则行级高亮（syntect），无语法树；需要结构化编辑（折叠/选择/语义）则启用 `tree-sitter`（依赖更多语法包，体积更大）；
- 高亮名称映射到主题语义色（`keyword`/`string` 等），颜色跟随主题。

## 评估

1. **不引入 Web/Scintilla/自研文本缓冲**。`gpui-base::input` 已提供 Rope 文本模型、多光标编辑基础、撤销栈、IME 组合接入（`EntityInputHandler`）、补全列表（用于表名/列名补全，可对接 `sql` 语法提示）。
2. **高亮选 `syntect`**：只增加 2 个依赖（`syntect`, `two-face`），约几百 KB 代码/数 MB 数据；SQL 在 extra_newlines 语法集内；相比 tree-sitter 语法包（tens of MB）更适合 v1。代价是行级正则高亮、没有语法树，但 SQL 编辑器 v1 不需要结构化折叠。
3. **大文本策略**（结合 syntect 后端自带阈值）：
   - ≤ 64 KB：沿用同步重解析，键入即高亮；
   - > 64 KB：后台解析 + 150 ms 防抖；期间允许输入，可接受短暂旧色；
   - 结果网格/大脚本只读查看：若后续基准显示 >1 MB 卡顿，再启虚拟化只读代码视图（按可见行渲染 + 行级高亮缓存），不在 P2 首版做。
4. **补全**：使用 `Input` 的补全输入框，数据源在 `omnipanel-app-core` 提供（表/列元数据缓存），不在 UI 层查库。

## 风险与待验证（P2 接入时补基准）

- 未启用 `syntect` 前无法测真实高亮耗时；P2 启用特性后需用 200 行 / 5,000 行 / 20,000 行 SQL 各测 10 次按键到完成高亮时间（目标：≤64 KB 文本 <16 ms，大文本首帧 <100 ms + 后台补齐）。
- `syntect` 首次语法集反序列化「数十毫秒」会落在首次打开 SQL 编辑器，需懒加载并显示骨架/延迟高亮。
- 二进制体积会增大，需在发布体积预算（≤50 MB）内复测（当前 release 43.5 MB，余量约 6 MB，需关注）。

## 结论

- **P2 SQL 编辑器复用 `gpui-component::input` + 启用 `syntect` 特性**，不造编辑器内核；补全与诊断通过既有 `EditorState`/输入 API 接入。
- 高亮走后台 + 防抖；大文本性能基准作为 P2 验收项之一。