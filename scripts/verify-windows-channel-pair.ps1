#requires -Version 7.4
[CmdletBinding()]
param([Parameter(Mandatory)][string]$Wang)
$ErrorActionPreference = 'Stop'
$PSNativeCommandUseErrorActionPreference = $true
if (!$IsWindows -or [Runtime.InteropServices.RuntimeInformation]::ProcessArchitecture -ne 'X64') {
    throw 'The focused channel pair probe needs Windows x64.'
}
$cli = (Resolve-Path -LiteralPath $Wang).Path
$repo = (Resolve-Path -LiteralPath "$PSScriptRoot/..").Path
$case = [IO.Directory]::CreateDirectory((Join-Path $repo ('build/channel-pair-proof/physical-' + [guid]::NewGuid().ToString('N')))).FullName
$src = Join-Path $repo 'crates/wang-cli/tests/support/channel_select_pair_workers.wang'
$previous = $env:WANG_AOT_CC
try {
    $env:WANG_AOT_CC = $null
    & $cli build $src -o $case --no-plugins
} finally { $env:WANG_AOT_CC = $previous }
$si=[Diagnostics.ProcessStartInfo]::new((Join-Path $case 'channel_select_pair_workers.exe'))
$si.UseShellExecute=$false; $si.CreateNoWindow=$true; $si.WorkingDirectory=$case
$si.RedirectStandardOutput=$true; $si.RedirectStandardError=$true
$p=[Diagnostics.Process]::Start($si)
function Marker($expected) {
    $line=$p.StandardOutput.ReadLineAsync()
    if(!$line.Wait(5000)) { throw "timeout at $expected" }
    if($line.Result -cne $expected) { throw "expected $expected, got $($line.Result)" }
}
function Gate($name) { [IO.File]::WriteAllText((Join-Path $case $name),'') }
function Inventory($count,$mainId,$mustWait) {
    $wait=[Diagnostics.Stopwatch]::StartNew()
    do {
        $p.Refresh()
        $threads=@($p.Threads)
        if ($threads.Count -eq $count) {
            if (!$mustWait -or @($threads | Where-Object { $_.Id -ne $mainId -and $_.ThreadState -eq 'Wait' }).Count -eq 1) {
                return ($threads | ForEach-Object Id | Sort-Object)
            }
        }
        Start-Sleep -Milliseconds 1
    } while($wait.Elapsed.TotalSeconds -lt 5)
    throw "expected $count thread(s) or parked state, got $($threads.Count)"
}
try {
    Marker 'baseline'; $base=@(Inventory 1 0 $false); Gate 'begin'
    Marker 'first parked'; $wait1=@(Inventory 2 $base[0] $true); Gate 'release'
    Marker '1'; Marker '9'; Marker 'first idle'; $idle1=@(Inventory 1 $base[0] $false); Gate 'second'
    Marker 'second parked'; $wait2=@(Inventory 2 $base[0] $true); Gate 'cancel'
    Marker 'second idle'; $idle2=@(Inventory 1 $base[0] $false); Gate 'exit'
    Marker 'pair drained'
    if(!$p.WaitForExit(5000) -or $p.ExitCode -ne 0 -or $p.StandardError.ReadToEnd() -ne '' -or $p.StandardOutput.ReadToEnd() -ne '') { throw 'invalid PE completion' }
    if ($idle1[0] -ne $base[0] -or $idle2[0] -ne $base[0] -or $base[0] -notin $wait1 -or $base[0] -notin $wait2) { throw 'unexpected OS identities' }
    'generated self-linked Wang PE: actual 1→2→1→2→1; observed each existing worker parked, then exact readiness and cancellation.'
} finally {
    if (!$p.HasExited) { $p.Kill($true) }
    $p.Dispose()
}
