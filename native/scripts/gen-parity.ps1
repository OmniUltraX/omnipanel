#requires -Version 7
<#
.SYNOPSIS
  生成下一代（GPUI 原生端）迁移 parity 清单。

.DESCRIPTION
  扫描现役 Tauri 后端的 #[tauri::command] 函数、前端事件常量与前端模块规模，
  输出到 native/docs/parity/ 下：
    - commands.md  677 个 Tauri 命令（按命令文件分组，勾选框表示 native 已迁移）
    - events.md    前端 App Event 常量清单
    - modules.md   前端模块规模 + 迁移优先级（Tier）

  用法（仓库任意目录）：
    pwsh native/scripts/gen-parity.ps1
#>

$ErrorActionPreference = 'Stop'
$repoRoot = (Resolve-Path (Join-Path $PSScriptRoot '..\..')).Path
$commandsDir = Join-Path $repoRoot 'src-tauri\src\commands'
$eventsFile = Join-Path $repoRoot 'frontend\src\ipc\events.ts'
$modulesDir = Join-Path $repoRoot 'frontend\src\modules'
$outDir = Join-Path $repoRoot 'native\docs\parity'
New-Item -ItemType Directory -Force -Path $outDir | Out-Null

# ── 1. Tauri commands ────────────────────────────────────────────────────────
$pattern = '(?ms)^[ \t]*#\[tauri::command[^\]]*\]\s*(?:\r?\n[ \t]*#\[[^\]]*\]\s*)*?(?:pub\s+)?(?:async\s+)?fn\s+([A-Za-z0-9_]+)'
$allCommands = [System.Collections.Generic.List[object]]::new()
$perFile = [ordered]@{}
foreach ($file in Get-ChildItem -Path $commandsDir -Recurse -Filter *.rs | Sort-Object FullName) {
    $rel = $file.FullName.Substring($commandsDir.Length + 1).Replace('\', '/')
    $text = Get-Content -LiteralPath $file.FullName -Raw
    $names = [regex]::Matches($text, $pattern) | ForEach-Object { $_.Groups[1].Value }
    if ($names.Count -gt 0) {
        $perFile[$rel] = @($names)
        foreach ($n in $names) { $allCommands.Add([pscustomobject]@{ Name = $n; File = $rel }) }
    }
}
$sb = [System.Text.StringBuilder]::new()
[void]$sb.AppendLine('# Tauri 命令迁移清单（parity）')
[void]$sb.AppendLine()
[void]$sb.AppendLine('> 自动生成：`pwsh native/scripts/gen-parity.ps1`。不要手改勾选状态以外的内容。')
[void]$sb.AppendLine('> 规则：native 端把对应能力落到 `omnipanel-app-core` / 模块后，把 `- [ ]` 改成 `- [x]`；不再迁移的标 `~~name~~ (deprecated)`。')
[void]$sb.AppendLine()
[void]$sb.AppendLine("共 **$($allCommands.Count)** 个命令，分布在 **$($perFile.Count)** 个命令文件。")
[void]$sb.AppendLine()
[void]$sb.AppendLine('## 汇总')
[void]$sb.AppendLine()
[void]$sb.AppendLine('| 命令文件 | 命令数 | 迁移进度 |')
[void]$sb.AppendLine('|---|---:|---|')
foreach ($k in $perFile.Keys) {
    [void]$sb.AppendLine("| ``$k`` | $($perFile[$k].Count) | 0 / $($perFile[$k].Count) |")
}
[void]$sb.AppendLine()
[void]$sb.AppendLine('## 明细')
foreach ($k in $perFile.Keys) {
    [void]$sb.AppendLine()
    [void]$sb.AppendLine("### ``$k`` ($($perFile[$k].Count))")
    [void]$sb.AppendLine()
    foreach ($n in $perFile[$k]) { [void]$sb.AppendLine("- [ ] ``$n``") }
}
Set-Content -LiteralPath (Join-Path $outDir 'commands.md') -Value $sb.ToString() -Encoding utf8

# ── 2. Frontend app events ───────────────────────────────────────────────────
$sb = [System.Text.StringBuilder]::new()
[void]$sb.AppendLine('# 前端 App Event 迁移清单（parity）')
[void]$sb.AppendLine()
[void]$sb.AppendLine('> 自动生成：`pwsh native/scripts/gen-parity.ps1`。来源：`frontend/src/ipc/events.ts`。')
[void]$sb.AppendLine('> native 端对应物：`omnipanel-app-core` 的强类型 `AppEvent` + UiBridge（按帧合并）。')
[void]$sb.AppendLine()
$eventCount = 0
if (Test-Path -LiteralPath $eventsFile) {
    $evText = Get-Content -LiteralPath $eventsFile -Raw
    $evMatches = [regex]::Matches($evText, 'export\s+const\s+([A-Z0-9_]+)\s*=\s*"([^"]+)"')
    $eventCount = $evMatches.Count
    [void]$sb.AppendLine("共 **$eventCount** 个事件常量。")
    [void]$sb.AppendLine()
    [void]$sb.AppendLine('| 常量 | 事件名 | native 状态 |')
    [void]$sb.AppendLine('|---|---|---|')
    foreach ($m in $evMatches) {
        [void]$sb.AppendLine("| ``$($m.Groups[1].Value)`` | ``$($m.Groups[2].Value)`` | [ ] |")
    }
}
Set-Content -LiteralPath (Join-Path $outDir 'events.md') -Value $sb.ToString() -Encoding utf8

# ── 3. Frontend modules + tier ───────────────────────────────────────────────
$tierByModule = @{
    workspace = 'Tier 1 (P2)'; settings = 'Tier 1 (P2)'; terminal = 'Tier 1 (P2)'
    database = 'Tier 1 (P2)'; server = 'Tier 1 (P2)'; assistant = 'Tier 1 (P2)'
    files = 'Tier 2 (P3)'; knowledge = 'Tier 2 (P3)'; docker = 'Tier 2 (P3)'
    cloud = 'Tier 2 (P3)'; protocol = 'Tier 2 (P3)'; tasks = 'Tier 2 (P3)'
    workflow = 'Tier 2 (P3)'; tags = 'Tier 2 (P3)'; importer = 'Tier 2 (P3)'; share = 'Tier 2 (P3)'
    plugins = 'Tier 3 (P3 后段)'; 'plugin-module' = 'Tier 3 (P3 后段)'; studio = 'Tier 3 (P3 后段)'
    clientSync = 'Tier 3 (P3 后段)'; teamSync = 'Tier 3 (P3 后段)'; 'ai-gateway' = 'Tier 3 (P3 后段)'
    runtime = 'Tier 3 (P3 后段)'
}
$rows = [System.Collections.Generic.List[object]]::new()
if (Test-Path -LiteralPath $modulesDir) {
    foreach ($d in Get-ChildItem -LiteralPath $modulesDir -Directory | Sort-Object Name) {
        $files = Get-ChildItem -LiteralPath $d.FullName -Recurse -File -Include *.ts, *.tsx
        $lines = 0
        foreach ($f in $files) { $lines += (Get-Content -LiteralPath $f.FullName | Measure-Object -Line).Lines }
        $rows.Add([pscustomobject]@{
            Module = $d.Name
            Files  = $files.Count
            Lines  = $lines
            Tier   = if ($tierByModule.ContainsKey($d.Name)) { $tierByModule[$d.Name] } else { '未分级' }
            Status = '[ ]'
        })
    }
}
$sb = [System.Text.StringBuilder]::new()
[void]$sb.AppendLine('# 前端模块迁移清单（parity）')
[void]$sb.AppendLine()
[void]$sb.AppendLine('> 自动生成：`pwsh native/scripts/gen-parity.ps1`。来源：`frontend/src/modules/*`（ts/tsx 行数）。')
[void]$sb.AppendLine('> Tier 定义见 `native/docs/NEXTGEN-MIGRATION-PLAN.md` §3/§4。')
[void]$sb.AppendLine()
[void]$sb.AppendLine('| 模块 | 文件数 | 行数 | 优先级 | native 状态 |')
[void]$sb.AppendLine('|---|---:|---:|---|---|')
foreach ($r in ($rows | Sort-Object -Property @{Expression='Tier'}, @{Expression='Lines';Descending=$true})) {
    [void]$sb.AppendLine("| ``$($r.Module)`` | $($r.Files) | $($r.Lines) | $($r.Tier) | $($r.Status) |")
}
$totalFiles = ($rows | Measure-Object -Property Files -Sum).Sum
$totalLines = ($rows | Measure-Object -Property Lines -Sum).Sum
[void]$sb.AppendLine()
[void]$sb.AppendLine("合计：**$($rows.Count)** 个模块，**$totalFiles** 个文件，**$totalLines** 行。")
Set-Content -LiteralPath (Join-Path $outDir 'modules.md') -Value $sb.ToString() -Encoding utf8

Write-Output "commands: $($allCommands.Count) / events: $eventCount / modules: $($rows.Count) -> $outDir"