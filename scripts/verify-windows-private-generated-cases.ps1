#requires -Version 7.4
# Private Windows x64 experiment. No production runtime asset or CLI is built.
[CmdletBinding()]
param([string]$TargetDirectory, [switch]$LinkedOnly, [switch]$ArcOnly)
if ($LinkedOnly -and $ArcOnly) { throw 'Choose a single private probe.' }
$ErrorActionPreference = 'Stop'
if (!$IsWindows -or [Runtime.InteropServices.RuntimeInformation]::ProcessArchitecture -ne 'X64') {
    throw 'This probe requires Win64 x64 MSVC.'
}
$root = (Resolve-Path -LiteralPath "$PSScriptRoot/..").Path
$work = [IO.Directory]::CreateDirectory("$root/build/private-generated-cases/$([guid]::NewGuid().ToString('N'))").FullName
"Private receipt directory: $work"

# Reuse only the bounded process helpers, never the full regression script.
$tokens = $null
$errors = $null
$ast = [Management.Automation.Language.Parser]::ParseFile(
    "$PSScriptRoot/verify-windows-resumable-tasks.ps1", [ref]$tokens, [ref]$errors)
if ($errors) { throw 'Cannot parse the Windows Job helpers.' }
foreach ($name in 'Initialize-ResumableJob','Get-ResumableLaunchMode','Launch','Stop-Child','Remaining-Ms') {
    $fn = $ast.Find({
        param($node)
        $node -is [Management.Automation.Language.FunctionDefinitionAst] -and $node.Name -eq $name
    }, $true)
    if (!$fn) { throw "Missing Windows Job helper: $name" }
    . ([ScriptBlock]::Create($fn.Extent.Text))
}
if ((Get-ResumableLaunchMode) -ne 'BeforeExecution') { throw 'Requires suspended process admission.' }

function RunBounded([string]$Stage, [string]$Exe, [string[]]$Argv, [int]$Ms, [int]$Expected = 0) {
    $child = Launch $Exe $Argv $root $Ms $Stage
    $proc = $child.Process
    $receipt = "$work/$Stage.log"
    try {
        $output = $proc.StandardOutput.ReadToEndAsync()
        if (!$proc.WaitForExit((Remaining-Ms $child $Ms))) { throw "Deadline: $Stage" }
        if (![Threading.Tasks.Task]::WaitAll([Threading.Tasks.Task[]]@($output,$child.ErrorOutput), 5000)) {
            throw "Stream timeout: $Stage"
        }
        $out = $output.Result
        $err = $child.ErrorOutput.Result
        [IO.File]::WriteAllText($receipt, "PID $($proc.Id) exit $($proc.ExitCode) ms $($child.Timer.ElapsedMilliseconds)`n$out`n$err")
        if ($proc.ExitCode -ne $Expected) { throw "$Stage exited $($proc.ExitCode): $out$err" }
        return [pscustomobject]@{ Out = $out; Err = $err }
    } finally {
        try {
            $child.Job.Stop(5000)
            if (!$proc.WaitForExit(5000) -or $child.Job.Active -ne 0) { throw "Unreaped Job: $Stage" }
            [IO.File]::AppendAllText($receipt, "`nReaped PID $($proc.Id) JobActive=0`n")
        } finally {
            Stop-Child $child
        }
    }
}
function CheckImage([string]$Mode, [string]$Name, [int]$Exit, [string]$Out, [string]$Err) {
    $env:WANG_PRIVATE_CASE_MODE = $Mode
    $actual = RunBounded "image-$Mode" "$work/$Name.exe" @() 15000 $Exit
    if ($actual.Out -cne $Out -or $actual.Err -cne $Err) {
        throw "Invalid $Mode output: $($actual.Out) / $($actual.Err)"
    }
    "PASS $Name $Mode"
}

$cl = (Get-Command cl.exe -ErrorAction SilentlyContinue).Source
if (!$cl) {
    $cl = (Get-ChildItem "$env:ProgramFiles/Microsoft Visual Studio/2022/*/VC/Tools/MSVC/*/bin/Hostx64/x64/cl.exe" -File |
        Sort-Object FullName -Descending | Select-Object -First 1).FullName
}
if (!$cl) { throw 'Cannot find x64 cl.exe. Supply an MSVC developer shell.' }
$ml = (Resolve-Path "$(Split-Path -Parent $cl)/ml64.exe").Path
$cargo = (Get-Command cargo.exe -ErrorAction Stop).Source
$asset = "$root/crates/wang-aot/assets/runtime-fs-x64-windows.obj"
$baseline = (Get-FileHash $asset).Hash
$source = "$root/crates/wang-aot/src"
$fixture = if ($ArcOnly) { "$root/crates/wang-aot/tests/fixtures/private_generated_arc_runtime.c" }
    else { "$root/crates/wang-aot/tests/fixtures/private_generated_case_runtime.c" }
$typeFlags = @('/DWANG_FREESTANDING')
if ($ArcOnly) { $typeFlags += '/Dwang_ownership=probe_real_ownership' }
$flags = @('/nologo','/O2','/Gy','/Gw','/GS-','/Zl','/Brepro','/TC','/c')
$save = @{}
foreach ($key in 'CL','_CL_','WANG_AOT_CC','WANG_AOT_MEMSTATS','WANG_PRIVATE_CASE_DIR',
        'WANG_PRIVATE_CASE_MODE','CARGO_TARGET_DIR','WANG_P01_TYPED_ASYNC','WANG_VM_ROOT_QUIESCENCE') {
    $save[$key] = [Environment]::GetEnvironmentVariable($key)
}
try {
    # PowerShell 7.5+ can turn [Environment] ... ($key,$null) into an
    # empty-but-present variable, sufficient to force the hosted AOT path.
    foreach ($key in $save.Keys) {
        if (Test-Path -LiteralPath "Env:$key") { Remove-Item -LiteralPath "Env:$key" }
        if (Test-Path -LiteralPath "Env:$key") { throw "Failed to unset $key" }
    }
    $env:WANG_PRIVATE_CASE_DIR = $work
    $env:CARGO_TARGET_DIR = if ($TargetDirectory) { [IO.Path]::GetFullPath($TargetDirectory) } else { "$root/target/private-generated" }
    $null = RunBounded 'adapter' $cl ($flags + @($fixture,"/Fo$work/probe.obj")) 45000
    $null = RunBounded 'types' $cl ($flags + $typeFlags + @("$source/runtime_types.c","/Fo$work/types.obj")) 60000
    $null = RunBounded 'stack' $ml @('/nologo','/c',"/Fo$work/stack.obj","$source/chkstk.asm") 30000
    $filter = if ($ArcOnly) { 'linker::private_generated_case::self_link_private_arc_cases' }
        elseif ($LinkedOnly) { 'linker::private_generated_case::self_link_private_linked_cases' }
        else { 'linker::private_generated_case::self_link_private_generated_cases' }
    $result = RunBounded 'self-link' $cargo @('test','--locked','--offline','-j2','-p','wang-aot',
        '--lib',$filter,'--','--exact','--ignored','--test-threads=1') 450000
    if ($result.Out -notmatch '1 passed; 0 failed') { throw "Missing private linker proof: $($result.Out)" }

    $row = "`u{001e}wang-test/1`ntest "
    $next = "recovered`n${row}b_recovered ... ok`n"
    if ($ArcOnly) {
        $failed = "${row}a_arc ... FAILED`n"
        $passed = "${row}a_arc ... ok`n$next"
        CheckImage I arc-init 1 "${row}a_init ... FAILED`n" "capture primary`n"
        CheckImage P arc-partial 1 "$failed$next" "capture primary`n"
        CheckImage C arc-body 1 "$failed$next" "case task context unavailable`n"
        CheckImage N arc-body 1 "$failed$next" "case task receipt unavailable`n"
        CheckImage R arc-body 0 "failed receipt`n$passed" ''
        CheckImage T arc-body 0 "failed receipt`n$passed" ''
        CheckImage O arc-body 0 "worker`njoined`n$passed" ''
    } elseif ($LinkedOnly) {
        $failed = "${row}a_linked ... FAILED`n"
        CheckImage L linked 1 "$failed$next" "linked primary`n"
        CheckImage X linked 1 $failed "linked primary`ncase cleanup timed out; stopped`n"
    } else {
        $failed = "${row}a_body ... FAILED`n"
        CheckImage I init 1 "${row}a_init ... FAILED`n${row}b_init ... FAILED`n" "init primary`ninit primary`n"
        CheckImage B body 1 "partial$failed$next" "body primary`n"
        CheckImage A body 1 "$failed$next" "case task context unavailable`n"
        CheckImage D body 1 "$failed$next" "case task dispatch rejected`n"
        CheckImage W worker 0 "${row}a_worker ... ok`n$next" "wang: task panic: worker local`n"
        CheckImage S body 1 "partial$failed" "body primary`ncase cleanup timed out; stopped`n"
    }
    Get-ChildItem "$work/*.exe" | Get-FileHash | ForEach-Object { "$($_.Hash) $($_.Path)" }
} finally {
    foreach ($key in $save.Keys) {
        if ($null -ne $save[$key]) { [Environment]::SetEnvironmentVariable($key,$save[$key]) }
        elseif (Test-Path -LiteralPath "Env:$key") { Remove-Item -LiteralPath "Env:$key" }
    }
    if ((Get-FileHash $asset).Hash -ne $baseline) { throw 'Production runtime asset changed.' }
}
