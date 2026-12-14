#requires -Version 7.4
[CmdletBinding()]
param([Parameter(Mandatory)][string]$Wang)
$ErrorActionPreference = 'Stop'
$PSNativeCommandUseErrorActionPreference = $true
if (!$IsWindows -or [Runtime.InteropServices.RuntimeInformation]::ProcessArchitecture -ne 'X64') {
    throw 'Windows x64 required'
}
$compiler = (Resolve-Path -LiteralPath $Wang).Path
$root = (Resolve-Path -LiteralPath "$PSScriptRoot/..").Path
$src = "$root/crates/wang-cli/tests/support/resumable_local_deadline_workers.wang"
$work = [IO.Directory]::CreateDirectory("$root/build/local-deadline-verify/$([guid]::NewGuid().ToString('N'))").FullName

function Read-Marker($Process) {
    $line = $Process.StandardOutput.ReadLineAsync()
    if (!$line.Wait(10000) -or $null -eq $line.Result) { throw 'Missing local deadline marker' }
    return $line.Result
}
function Thread-Ids($Process) {
    $Process.Refresh()
    return @($Process.Threads | ForEach-Object Id | Sort-Object)
}
function Gate($Process, $Predicate) {
    $stopwatch = [Diagnostics.Stopwatch]::StartNew()
    while (!$Process.HasExited -and $stopwatch.ElapsedMilliseconds -lt 10000) {
        $ids = @(Thread-Ids $Process)
        if (& $Predicate $ids) { return $ids }
        Start-Sleep -Milliseconds 5
    }
    throw 'Missing physical thread lifecycle state'
}

$old = $env:WANG_AOT_CC
try {
    $env:WANG_AOT_CC = $null
    & $compiler build $src -o "$work/pe" --no-plugins | Out-Host
    $pack = Get-Content -Raw -LiteralPath "$work/pe/wang.pack.json" | ConvertFrom-Json
    if ($pack.target -ne 'bin-aot' -or !$pack.retention.pe_runtime) { throw 'Not an in-tree self-linked PE' }
    $info = [Diagnostics.ProcessStartInfo]::new("$work/pe/resumable_local_deadline_workers.exe")
    $info.WorkingDirectory = $work
    $info.UseShellExecute = $false
    $info.CreateNoWindow = $true
    $info.RedirectStandardOutput = $true
    $info.RedirectStandardError = $true
    $native = [Diagnostics.Process]::Start($info)
    try {
        $err = $native.StandardError.ReadToEndAsync()
        if ((Read-Marker $native) -cne 'timer baseline') { throw 'Wrong baseline marker' }
        $before = @(Gate $native { param($ids) $ids.Count -ge 2 })
        [IO.File]::WriteAllText("$work/start-produced-deadline", '')
        $arrived = @((Read-Marker $native), (Read-Marker $native))
        if (Compare-Object @('deadline prologue', 'scope waiting') $arrived) {
            throw "Unexpected start markers: $arrived"
        }
        $parked = @(Gate $native { param($ids) !(Compare-Object $before $ids) })
        [IO.File]::WriteAllText("$work/cancel-produced-deadline", '')
        if ((Read-Marker $native) -cne 'scope cancelled and drained' -or !$native.WaitForExit(10000) -or $native.ExitCode -ne 0) {
            throw 'Local deadline cancellation/drain failed'
        }
        if ($native.StandardOutput.ReadToEnd() -cne '' -or $err.Result -cne '') { throw 'Unexpected worker continuation or diagnostic' }
        "Default PE actual OS threads: $($before.Count) -> $($parked.Count); identical baseline IDs with the existing timer reactor."
    } finally {
        if (!$native.HasExited) { $native.Kill($true) }
        $native.Dispose()
    }
} finally {
    $env:WANG_AOT_CC = $old
}
