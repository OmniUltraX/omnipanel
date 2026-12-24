# 性能基线复现脚本（Windows，交互式桌面）
# 用法：pwsh -File native\scripts\bench-baseline.ps1
# 说明：
# - 启动/内存需由 Explorer 拉起 GUI（直接子进程创建 ConPTY/窗口可能与交互桌面不同）；
# - 回显延迟使用 release 示例 echo_latency.exe（若已构建），同样经 Explorer 拉起；
# - 脚本会结束已有的 omnipanel-native 进程，避免干扰测量。

param(
    [string]$Exe = (Join-Path $PSScriptRoot '..\..\target\release\omnipanel-native.exe'),
    [string]$EchoExe = (Join-Path $PSScriptRoot '..\..\target\release\examples\echo_latency.exe'),
    [int]$Runs = 3,
    [int]$IdleSeconds = 3
)

$ErrorActionPreference = 'Stop'
$Exe = (Resolve-Path -LiteralPath $Exe).Path
if (-not (Test-Path -LiteralPath $Exe)) { throw "未找到 $Exe，请先 cargo build --release -p omnipanel-native" }

function Stop-App {
    Get-Process omnipanel-native -ErrorAction SilentlyContinue | Stop-Process -Force -ErrorAction SilentlyContinue
    Start-Sleep -Milliseconds 400
}

Write-Output "## 二进制体积"
$exeInfo = Get-Item -LiteralPath $Exe
Write-Output ("size_bytes={0} size_mib={1:N2}" -f $exeInfo.Length, ($exeInfo.Length / 1MB))

Write-Output "`n## 启动与空闲内存（Explorer 拉起，Runs=$Runs）"
$starts = @()
$memRows = @()
for ($i = 1; $i -le $Runs; $i++) {
    Stop-App
    $launchAt = Get-Date
    Start-Process explorer.exe -ArgumentList ('"' + $Exe + '"')
    $deadline = $launchAt.AddSeconds(15)
    $proc = $null
    while ((Get-Date) -lt $deadline) {
        $proc = Get-Process omnipanel-native -ErrorAction SilentlyContinue |
            Where-Object { $_.StartTime -ge $launchAt.AddSeconds(-1) } |
            Sort-Object StartTime -Descending | Select-Object -First 1
        if ($proc -and $proc.MainWindowHandle -ne 0) { break }
        Start-Sleep -Milliseconds 50
    }
    if (-not $proc -or $proc.MainWindowHandle -eq 0) {
        Write-Output "run=$i window_timeout"
        continue
    }
    $windowAt = Get-Date
    $shellMs = [math]::Round(($windowAt - $launchAt).TotalMilliseconds)
    $proc.Refresh()
    $startToWindowMs = [math]::Round(($windowAt - $proc.StartTime).TotalMilliseconds)
    $starts += $startToWindowMs
    Write-Output ("run={0} process_start_to_window_ms={1} shell_elapsed_ms={2}" -f $i, $startToWindowMs, $shellMs)

    Start-Sleep -Seconds $IdleSeconds
    $proc.Refresh()
    $ts = $proc.Threads.Count
    $memRows += [pscustomobject]@{
        Run = $i
        WorkingSetMB = [math]::Round($proc.WorkingSet64 / 1MB, 1)
        PrivateMB = [math]::Round($proc.PrivateMemorySize64 / 1MB, 1)
        PeakWorkingSetMB = [math]::Round($proc.PeakWorkingSet64 / 1MB, 1)
        Threads = $ts
        Handles = $proc.HandleCount
    }
}
Stop-App
if ($starts.Count -gt 0) {
    $sorted = $starts | Sort-Object
    $median = $sorted[[int][math]::Floor($sorted.Count / 2)]
    Write-Output ("start_to_window_median_ms={0} samples={1}" -f $median, ($starts -join ','))
}
$memRows | Format-Table -AutoSize | Out-String | Write-Output

Write-Output "## 回显延迟（PTY 环回 + OutputPump 路径）"
if (-not (Test-Path -LiteralPath $EchoExe)) {
    Write-Output "未找到 echo_latency.exe，先运行：cargo build --release -p omnipanel-app-core --example echo_latency"
} else {
    $tmpDir = Join-Path $env:TEMP ("omnipanel-bench-" + [guid]::NewGuid().ToString('N'))
    New-Item -ItemType Directory -Path $tmpDir | Out-Null
    $res = Join-Path $tmpDir 'echo_result.txt'
    $out = Join-Path $tmpDir 'echo_stdout.txt'
    $cmd = Join-Path $tmpDir 'run_echo_bench.cmd'
    $content = "@echo off`r`n`"$EchoExe`" `"$res`" > `"$out`" 2>&1`r`n"
    [System.IO.File]::WriteAllText($cmd, $content, (New-Object System.Text.UTF8Encoding($false)))
    Start-Process explorer.exe -ArgumentList ('"' + $cmd + '"')
    $deadline = (Get-Date).AddSeconds(40)
    while ((Get-Date) -lt $deadline -and -not (Test-Path -LiteralPath $res)) { Start-Sleep -Milliseconds 200 }
    if (Test-Path -LiteralPath $res) {
        Get-Content -LiteralPath $res | Write-Output
    } else {
        Write-Output "echo_latency_timeout"
        if (Test-Path -LiteralPath $out) { Get-Content -LiteralPath $out | Write-Output }
    }
    Remove-Item -LiteralPath $tmpDir -Recurse -Force -ErrorAction SilentlyContinue
}