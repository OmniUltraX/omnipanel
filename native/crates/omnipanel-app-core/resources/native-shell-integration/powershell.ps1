# OmniPanel Shell Integration for PowerShell 7/5
# Emits OSC 133 sequences for command boundary detection (Blocks)
# Compatible with Kitty/WezTerm/Warp shell integration protocol

# Native safe startup must not evaluate user/global profiles or import their
# history. The host is launched with -NoProfile before this script runs.
if ($env:OMNIPANEL_NATIVE_SAFE_STARTUP -ne '1') {
    $__omnipanel_profiles = @(
        $PROFILE.AllUsersAllHosts,
        $PROFILE.AllUsersCurrentHost,
        $PROFILE.CurrentUserAllHosts,
        $PROFILE.CurrentUserCurrentHost
    )
    foreach ($__omnipanel_profile in $__omnipanel_profiles) {
        if ($__omnipanel_profile -and (Test-Path -LiteralPath $__omnipanel_profile)) {
            try { . $__omnipanel_profile } catch { }
        }
    }
} else {
    # Set a native-owned path before the first ReadLine, not the real PS history.
    if (Get-Command Set-PSReadLineOption -ErrorAction SilentlyContinue) {
        Set-PSReadLineOption -HistorySaveStyle SaveNothing -HistorySavePath (Join-Path $PSScriptRoot 'native-isolated-history.txt')
    }
}

# The native Enter router clears an intercepted draft with Ctrl-U. Windows
# PSReadLine's default key map does not guarantee that Unix binding (it can
# insert literal ^U). Bind a whole-line revert only in this integrated session.
$global:__omnipanel_line_clear_ready = $false
if (Get-Command Set-PSReadLineKeyHandler -ErrorAction SilentlyContinue) {
    try {
        Set-PSReadLineKeyHandler -Chord Ctrl+u -Function RevertLine -ErrorAction Stop
        # PSReadLine has no PowerShell engine PreCommand event. Mark the actual
        # interactive Enter immediately before its standard AcceptLine behavior.
        # Capture still requires the later real prompt D plus its actual exit code.
        Set-PSReadLineKeyHandler -Chord Enter -ScriptBlock {
            [Console]::Write("$([char]27)]133;C$([char]7)")
            [Microsoft.PowerShell.PSConsoleReadLine]::AcceptLine()
        } -ErrorAction Stop
        $global:__omnipanel_line_clear_ready = $true
    } catch {
        Write-Warning 'Native AI passthrough disabled: ReadLine integration unavailable.'
    }
}

function global:OmniPanel-EmitOsc {
    param([string]$Osc)
    [Console]::Write("$([char]27)]$Osc$([char]7)")
}

# The application marks submitted commands Busy. PowerShell has no portable
# PreCommand/PostCommand engine events; complete the cycle in prompt instead.
# Save original prompt and replace
if (Test-Path function:\prompt) {
    $function:__omnipanel_orig_prompt = $function:prompt
}
Set-Item -Path function:\global:prompt -Value { global:OmniPanel-Prompt }

function global:OmniPanel-Prompt {
    # Capture success before running any helper command (which changes $?).
    $previousOk = $?
    $previousExit = if ($previousOk) { 0 } elseif ($null -ne $global:LASTEXITCODE -and $global:LASTEXITCODE -ne 0) { $global:LASTEXITCODE } else { 1 }
    if ($global:__omnipanel_cmd_started) {
        OmniPanel-EmitOsc "133;D;$previousExit"
    }
    $promptText = if ($function:__omnipanel_orig_prompt) {
        [string](& $function:__omnipanel_orig_prompt)
    } else {
        "PS $($executionContext.SessionState.Path.CurrentLocation)$('>' * ($nestedPromptLevel + 1)) "
    }
    $cwd = [string]$executionContext.SessionState.Path.CurrentLocation
    $global:__omnipanel_cmd_started = $true
    # Return one host-rendered string: A, cwd, actual prompt text, B. Emitting B
    # before returning promptText would capture an empty prompt in the native VT.
    # A prompt without a working edit-line clear must remain untrusted for AI.
    $promptEnd = if ($global:__omnipanel_line_clear_ready) { "$([char]27)]133;B$([char]7)" } else { '' }
    "$([char]27)]133;A$([char]7)$([char]27)]1337;CurrentDir=$cwd$([char]7)$promptText$promptEnd"
}

function global:__omnipanel_emit_history {
    param([int]$Max = 5000)
    if ($env:OMNIPANEL_NATIVE_SAFE_STARTUP -eq '1') {
        OmniPanel-EmitOsc "1337;HistoryBlobEnd"
        return
    }
    $lines = @()
    if (Get-Command Get-PSReadLineOption -ErrorAction SilentlyContinue) {
        try {
            $path = (Get-PSReadLineOption).HistorySavePath
            if ($path -and (Test-Path -LiteralPath $path)) {
                $lines = @(Get-Content -LiteralPath $path -ErrorAction SilentlyContinue | Select-Object -Last $Max)
            }
        } catch { }
    }
    if (-not $lines -or $lines.Count -eq 0) {
        $lines = @(Get-History -Count $Max -ErrorAction SilentlyContinue | ForEach-Object { $_.CommandLine })
    }
    if ($lines -and $lines.Count -gt 0) {
        $filtered = [System.Collections.Generic.List[string]]::new()
        foreach ($cmd in $lines) {
            if ([string]::IsNullOrWhiteSpace($cmd)) { continue }
            if ($cmd -match '^__omnipanel_' -or $cmd -match '__OMNIPANEL_SHELL_INT') { continue }
            $filtered.Add([string]$cmd)
        }
        if ($filtered.Count -gt 0) {
            $text = [string]::Join("`n", $filtered)
            $blob = [Convert]::ToBase64String([System.Text.Encoding]::UTF8.GetBytes($text))
            $chunkSize = 8192
            for ($pos = 0; $pos -lt $blob.Length; $pos += $chunkSize) {
                $len = [Math]::Min($chunkSize, $blob.Length - $pos)
                $chunk = $blob.Substring($pos, $len)
                OmniPanel-EmitOsc "1337;HistoryPart=$chunk"
            }
        }
    }
    OmniPanel-EmitOsc "1337;HistoryBlobEnd"
}

Set-Alias -Name __omnipanel_history_sync__ -Value __omnipanel_emit_history -Scope Global -Force
