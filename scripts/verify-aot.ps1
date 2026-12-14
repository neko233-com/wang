#requires -Version 7.5
# Compare default Cranelift output with the interpreter in separate working folders.
param([string]$Wang = "$PSScriptRoot/../target/release/wang.exe")
$ErrorActionPreference = 'Stop'
$cli = (Get-Item -LiteralPath $Wang).FullName
$root = Split-Path $PSScriptRoot
$work = [IO.Directory]::CreateDirectory("$root/build/aot-parity/$([guid]::NewGuid().ToString('N'))").FullName
function Snapshot([string]$Folder,[string]$Exe,[string[]]$Arguments) {
    [void][IO.Directory]::CreateDirectory($Folder)
    Push-Location $Folder
    try {
        & $Exe @Arguments >stdout 2>stderr
        if ($LASTEXITCODE) { throw "Exit $LASTEXITCODE (see $Folder/stderr)" }
    } finally { Pop-Location }
}
function Lines($File) {
    return @([IO.File]::ReadAllLines($File) -replace '^\d{4}-\d\d-\d\dT\S+ ','') -join [char]10
}
$samples = 'typed-operators.test','async','particle_replay','integer-boundaries.test','call-arguments.test','nested-field.test','match-expressions.test','hello','soa','value_layout','task_scope','class','enum_state','dispatch_match','reflection_schema','tour','gc','interface','linq','logging','coroutine','scoped-fallible'
foreach ($name in $samples) {
    $file = if ($name -eq 'scoped-fallible') {
        "$root/crates/wang-cli/tests/support/fallible_panic.wang"
    } elseif ($name.EndsWith('.test')) { "$root/tests/$name.wang" } else { "$root/examples/$name.wang" }
    $out = "$work/$name"
    Snapshot "$out/vm" $cli @('run',$file)
    $build = @('build', $file, '-o', "$out/bin")
    if ($name -eq 'scoped-fallible') { $build += '--no-plugins' }
    & $cli @build >"$out/compile.log"
    if ($LASTEXITCODE) { throw "Compilation failed: $file" }
    if ($name -eq 'scoped-fallible') {
        $pack = Get-Content -LiteralPath "$out/bin/wang.pack.json" -Raw | ConvertFrom-Json
        if ($pack.target -cne 'bin-aot') { throw 'Fallible task sample did not produce strict native output' }
    }
    $exe = if ($IsWindows) {
        Get-ChildItem -LiteralPath "$out/bin" -Filter '*.exe' -File
    } else {
        Get-ChildItem -LiteralPath "$out/bin" -File | Where-Object {
            $_.UnixFileMode -band [IO.UnixFileMode]::UserExecute -and $_.Extension -ne '.json'
        }
    }
    $exe = @($exe)
    if ($exe.Count -ne 1) { throw "Expected one native executable: $out/bin" }
    Snapshot "$out/aot" $exe[0].FullName @()
    foreach ($channel in 'stdout','stderr') {
        $a="$out/vm/$channel"
        $b="$out/aot/$channel"
        if ($name -eq 'coroutine' -and $channel -eq 'stdout') {
            $left=[IO.File]::ReadAllLines($a)
            $right=[IO.File]::ReadAllLines($b)
            if (($left | Sort-Object) -join '|' -cne (($right | Sort-Object) -join '|')) { throw "Coroutine event mismatch: $out" }
            foreach ($prefix in 'worker 1','worker 2','main') {
                $events=@($left -like "$prefix*")
                if (!$events.Count -or ($events -join '|') -cne (($right -like "$prefix*") -join '|')) { throw "Order mismatch: $prefix" }
            }
        } elseif ($name -eq 'logging') {
            if ((Lines $a) -cne (Lines $b)) { throw "Logging mismatch: $channel" }
        } elseif ((Get-FileHash $a).Hash -ne (Get-FileHash $b).Hash) { throw "Mismatch: $name/$channel ($out)" }
    }
    if ($name -eq 'scoped-fallible') {
        $stdout = 'before-panic','false','true','false','true','main-survived'
        $stderr = 'wang: task panic: scoped-ä-失败'
        if ((Lines "$out/vm/stdout") -cne ($stdout -join [char]10) -or (Lines "$out/vm/stderr") -cne $stderr) {
            throw "Fallible task outcome changed or execution continued after Panic ($out)"
        }
    }
    if ($name -eq 'particle_replay') {
        $frames = [IO.File]::ReadAllLines("$out/vm/stdout")
        if ($frames.Count -ne 10000 -or $frames[0] -cne '1:6672:-8769' -or $frames[-1] -cne '10000:1106562:-868683') {
            throw "Unexpected particle replay: $out"
        }
    }
    if ($name -eq 'typed-operators.test' -and (Lines "$out/vm/stdout") -cne '18446744073709551615') {
        throw "Unexpected uint64 display: $out"
    }
    if ($name -eq 'logging' -and (Lines "$out/vm/build/logs/app.log") -cne (Lines "$out/aot/build/logs/app.log")) { throw 'Log file mismatch' }
    "$name ok"
}
# Worker order and IDs vary, but no detached work may vanish on main return.
$out = "$work/mn"
& $cli build "$root/examples/mn.wang" --no-plugins -o "$out/bin"
if ($LASTEXITCODE) { throw 'Compilation failed: mn' }
$program = if ($IsWindows) { "$out/bin/mn.exe" } else { "$out/bin/mn" }
Snapshot "$out/aot" $program @()
$lines = [IO.File]::ReadAllLines("$out/aot/stdout")
$ids = foreach ($line in $lines) {
    if ($line -cmatch '^worker (\d+) thread=([1-9]\d*)$') { [int]$Matches[1] }
    elseif ($line -cne 'main end') { throw "Unexpected worker output: $line" }
}
if ($lines.Count -ne 33 -or (($ids | Sort-Object) -join ',') -cne ((0..31) -join ',')) {
    throw "Missing or duplicated workers: $out"
}
"AOT consistency: $($samples.Count) samples and 32 workers passed; $work"
