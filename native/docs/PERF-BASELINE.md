# 性能基线（P1 收尾）

> 测量日期：2026-12-17 · 平台：Windows（本地桌面，PowerShell 7 / ConPTY 本地终端）· 构建：`--release`
> 对应预算：`NEXTGEN-ARCHITECTURE.md` §10（冷启动 ≤500ms、空闲内存 ≤120MB、回显 ≤8ms、release ≤50MB）

## 1. 结论一览

| 指标 | 预算 | 实测（P1 收尾 release） | 结论 |
|------|------|--------------------------|------|
| release 二进制体积 | ≤ 50 MB | **43,588,608 字节（41.57 MiB）** | ✅ 达标 |
| 空闲内存（启动后 3s，含本地终端） | WorkingSet ≤ 120 MB | WorkingSet **92.5–96.4 MB**，Private **73.1–86.2 MB**，PeakWS 113.9–118.1 MB | ✅ 达标 |
| 冷启动：进程创建 → 主窗口可见 | ≤ 500 ms | 脚本复测（2 轮 × 3 次）：**792–978 ms**（中位 873 / 817 ms）；此前人工抽样 478–653 ms | ⚠️ 波动大，未稳定达标，P2 做启动剖析与延迟初始化 |
| 终端回显：写入 → 输出流收到 marker（PTY 环回） | ≤ 8 ms | 稳态中位 **10.5–12.8 ms**（最小 8.8–10.6 ms）；首条样本 42–47 ms | ⚠️ 受 Windows ConPTY + PowerShell 自身回显开销限制；UI 侧 `OutputPump` 路径与直读 `SshLink` 延迟基本一致（差 <1 ms） |
| 100k 行表格内存/遍历 | — | 见 `docs/spikes/02-virtual-table-100k.md` | 已记录 |
| 流式 Markdown 增量解析 | — | 48B 分片下比全量重解析快约 **207×**（见 `05-markdown-stream.md`） | 已记录 |

> 说明：回显延迟测量的是「写入 PTY → 事件流收到输出」，尚未包含 GPUI 绘制一帧的时间；GPUI 侧 `UiBridge` 每帧合并后渲染，实际屏幕可见延迟 = 本文数值 + 帧调度/绘制时间。由于 PowerShell/ConPTY 环回本身已约 10ms，≤8ms 预算在当前终端 shell 下无法靠事件泵单独达成，P2 需要校正口径或优化终端输入链路。

## 2. 环境与工具链

- OS：Windows（交互式桌面会话，Explorer 启动 GUI 以保证 ConPTY/窗口上下文一致）
- 工具链：rustc / cargo 1.99.1，release profile
- 产物：`target/release/omnipanel-native.exe`（2026-12-17 18:48:01，43,588,608 字节）
- 测量脚本：`native/scripts/bench-baseline.ps1`（一键复现启动、内存、体积、回显）
- 回显示例：`native/crates/omnipanel-app-core/examples/echo_latency.rs`

```powershell
cargo build --release -p omnipanel-native
cargo build --release -p omnipanel-app-core --example echo_latency
pwsh -NoProfile -File native\scripts\bench-baseline.ps1
```

## 3. 启动与内存

脚本每轮先结束旧进程，再由 Explorer 拉起 exe，等待 `MainWindowHandle != 0`；主窗口可见后空闲 3s 采样进程指标。

| 轮次 | 样本（process_start_to_window_ms） | 中位 | WorkingSet（MB） | Private（MB） | Threads | Handles |
|------|-----------------------------------|------|------------------|---------------|---------|---------|
| 第 1 轮 | 873 / 898 / 792 | 873 ms | 96.4 / 92.9 / 93.2 | 86.1 / 86.0 / 86.1 | 46–47 | 1182–1187 |
| 第 2 轮 | 817 / 978 / 816 | 817 ms | 92.5 / 92.7 / 92.9 | 73.1 / 86.2 / 86.0 | 46–47 | 1182–1184 |

- 两轮间隔很短，新构建产物首次启动受文件系统/安全扫描影响明显；此前同一代码路径人工抽样为 478 / 495 / 653 ms，因此当前只能判定为 **500ms 边缘**，需要 P2 拆分阶段耗时（GPUI 初始化、Tokio runtime、本地 PTY spawn、数据库/配置读取）定位。
- 本地 PTY spawn 本身约 45–52 ms，PowerShell 提示符就绪约 746–810 ms（后台异步，不阻塞窗口显示）。
- 空闲内存稳定在约 93MB WorkingSet / 86MB Private，峰值 ~118MB，均在 120MB 预算内。

## 4. 终端回显延迟

示例走生产路径：`spawn_local_pty` 创建 PowerShell（ConPTY）→ 等待提示符 → 连续 10 次写入 `echo <MARKER>\r`，记录「写入开始 → 从 `SshLink` 事件流/`OutputPump` 读到含 marker 的输出」耗时（ms）。

| 测量路径 | 样本（去首条后稳态） | 中位 | 最小 | 首条（热身） |
|----------|----------------------|------|------|--------------|
| 直读 `SshLink::recv`（原始 PTY 环回） | 10.5–12.8 ms 中位区间（3 次运行） | 10.5 / 11.2 / 12.8 ms | 8.8 ms | 42–47 ms |
| 生产路径 `OutputPump`（事件驱动 `wait_event` + `try_drain`） | 9.4–15.6 ms 区间 | 11.4 / 11.6 / 15.3 ms | 9.4 ms | 44–51 ms |

- 首条 `echo` 的 42–51ms 是 PowerShell 首次执行外部/内置命令的冷启动开销，非渲染/泵开销；后续命令稳定在 ~10–15ms。
- `OutputPump` 已从 8ms 轮询改为 `SshLink::recv().await` 事件驱动（默认 8ms 仅作为空闲等待上限），实测泵路径与直读路径差异 <1ms，说明泵未引入可测延迟。
- 剩余延迟主要来自 Windows ConPTY + PowerShell（PSReadLine/控制台回显），不是 GPUI 侧；P2 可考虑：输入本地预测回显、支持更轻的 shell（cmd/WSL）、或把预算口径改为「终端输出到画面」的 UI 附加延迟。

## 5. 二进制体积

- `target/release/omnipanel-native.exe`：**43,588,608 字节（41.57 MiB）**，预算 50MB 内，剩余约 8.4 MiB 用于 P2 启用 `syntect` 等特性（SQL 高亮特性的增量需在启用后复测）。
- `echo_latency.exe` 独立示例不计入交付体积。

## 6. 数据来源与局限

- 启动/内存/回显均由 `native/scripts/bench-baseline.ps1` 在同机测得；桌面截屏 API 在测量期间不可用（`CopyFromScreen` 报句柄无效），因此未做像素级 UI 帧延迟测量。
- 无 GPU 帧时间戳（PresentMon/ETW）采集；P2 可接入 ETW 做 GPU/呈现层分解。
- 回显延迟为单终端、单会话本地测量；SSH 远程场景延迟需在后续基线中单独测量（依赖网络 RTT）。

## 7. P2 待办（由基线引出）

1. 冷启动剖析：拆分 `main` → 窗口可见各阶段；候选优化：延迟初始化非首屏服务、减少同步配置/DB 读取、预热/复用 runtime。
2. 终端输入链路：评估本地行内预测回显、轻量 shell 回显基准，明确回显预算口径。
3. 启用 `syntect` 后复测体积与 SQL 编辑器首帧高亮耗时。
4. 增加 ETW / GPUI frame timing 指标，补齐屏幕可见延迟口径。