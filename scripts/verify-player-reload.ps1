#requires -Version 7.4
# Exercise the embedded host, not the CLI's separate source watcher.
param(
    [Parameter(Mandatory)][string]$Wang,
    [Parameter(Mandatory)][string]$Player
)
$ErrorActionPreference = 'Stop'
$PSNativeCommandUseErrorActionPreference = $true
$cli = (Resolve-Path -LiteralPath $Wang).Path
$exe = (Resolve-Path -LiteralPath $Player).Path
$work = [IO.Directory]::CreateDirectory("$PSScriptRoot/../build/hot-player/$([guid]::NewGuid().ToString('N'))").FullName
Push-Location -LiteralPath $work
try {
    'fn main() { while (true) { Io.Println("plugin-v1"); Time.SleepMs(100); } }' |
        Set-Content -LiteralPath v1.wang -Encoding utf8NoBOM
    'fn main() { Io.Println("plugin-v2"); }' |
        Set-Content -LiteralPath v2.wang -Encoding utf8NoBOM
    & $cli build-lib v1.wang -o live.wanglib
    & $cli build-lib v2.wang -o next.wanglib

    $start = [Diagnostics.ProcessStartInfo]::new($exe)
    $start.UseShellExecute = $false
    $start.CreateNoWindow = $true
    $start.WorkingDirectory = $work
    $start.RedirectStandardOutput = $true
    $start.RedirectStandardError = $true
    $start.Environment['WANG_PLUGIN'] = "$work/live.wanglib"
    [void]$start.Environment.Remove('WANG_PLUGIN_ONCE')
    $child = [Diagnostics.Process]::Start($start)
    try {
        $errors = $child.StandardError.ReadToEndAsync()
        $first = $child.StandardOutput.ReadLineAsync().WaitAsync([TimeSpan]::FromSeconds(10)).GetAwaiter().GetResult()
        if ($first -cne 'plugin-v1') { throw "Expected v1, got '$first'" }
        $rest = $child.StandardOutput.ReadToEndAsync()
        [IO.File]::Move("$work/next.wanglib", "$work/live.wanglib", $true)
        # Only v2 returns. Queuing alone is not evidence of installation.
        if (!$child.WaitForExit(10000)) { throw 'Timed out waiting for v2 to finish' }
        $text = $rest.GetAwaiter().GetResult()
        $log = $errors.GetAwaiter().GetResult()
        if ($child.ExitCode -ne 0 -or $text -cnotmatch '^(plugin-v1\r?\n)*plugin-v2\r?\n$' -or
            $log -cnotmatch 'queued replacement: v2 ' -or $log -match 'hot-swap rejected') {
            throw "In-process replacement failed: $text $log"
        }
        'Embedded player: v1 -> v2, normal exit'
    } finally {
        if (!$child.HasExited) { $child.Kill(); $child.WaitForExit() }
        $child.Dispose()
    }
} finally {
    Pop-Location
}
