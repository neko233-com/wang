#requires -Version 7.5
# Compare native C++17 output with the interpreter in separate working folders.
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
$samples = 'integer-boundaries.test','call-arguments.test','nested-field.test','match-expressions.test','hello','class','enum_state','dispatch_match','reflection_schema','tour','gc','interface','linq','logging','coroutine'
foreach ($name in $samples) {
    $file = if ($name.EndsWith('.test')) { "$root/tests/$name.wang" } else { "$root/examples/$name.wang" }
    $out = "$work/$name"
    Snapshot "$out/vm" $cli @('run',$file)
    & $cli build-cpp $file -o "$out/bin" >"$out/compile.log"
    if ($LASTEXITCODE) { throw "Compilation failed: $file" }
    $exe = if ($IsWindows) {
        Get-ChildItem -LiteralPath "$out/bin" -Filter '*.exe' -File
    } else {
        # codegen::sanitize_file replaces the dot in e.g. call-arguments.test.
        $stem = $name -creplace '[^a-zA-Z0-9_-]', '_'
        Get-ChildItem -LiteralPath "$out/bin" -File | Where-Object { $_.Name -ceq $stem }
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
    if ($name -eq 'logging' -and (Lines "$out/vm/build/logs/app.log") -cne (Lines "$out/aot/build/logs/app.log")) { throw 'Log file mismatch' }
    "$name ok"
}
"AOT consistency: $($samples.Count) samples passed; $work"
