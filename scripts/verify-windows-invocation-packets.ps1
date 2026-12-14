#requires -Version 7.4
# Private Windows x64 experiment. No production runtime asset or CLI is built.
[CmdletBinding()]
param([string]$TargetDirectory)
$ErrorActionPreference = 'Stop'
if (!$IsWindows -or [Runtime.InteropServices.RuntimeInformation]::ProcessArchitecture -ne 'X64') {
    throw 'This probe requires Win64 x64 MSVC.'
}
$root = (Resolve-Path -LiteralPath "$PSScriptRoot/..").Path
$work = [IO.Directory]::CreateDirectory("$root/build/invocation-packets/$([guid]::NewGuid().ToString('N'))").FullName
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
    $env:WANG_PACKET_TEST_MODE = $Mode
    $actual = RunBounded "image-$Mode" "$work/$Name.exe" @() 15000 $Exit
    if ($actual.Out -cne $Out -or $actual.Err -cne ("$Err"+"packet proof ok`n")) {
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
$fixture = "$root/crates/wang-aot/tests/fixtures/invocation_packet_runtime.c"
$typeFlags = @('/DWANG_FREESTANDING','/Dwang_ownership=probe_real_ownership')
$flags = @('/nologo','/O2','/Gy','/Gw','/GS-','/Zl','/Brepro','/TC','/c')
$save = @{}
foreach ($key in 'CL','_CL_','WANG_AOT_CC','WANG_AOT_MEMSTATS','WANG_PACKET_TEST_DIR',
        'WANG_PACKET_TEST_MODE','CARGO_TARGET_DIR','WANG_P01_TYPED_ASYNC','WANG_VM_ROOT_QUIESCENCE') {
    $save[$key] = [Environment]::GetEnvironmentVariable($key)
}
try {
    # PowerShell 7.5+ can turn [Environment] ... ($key,$null) into an
    # empty-but-present variable, sufficient to force the hosted AOT path.
    foreach ($key in $save.Keys) {
        if (Test-Path -LiteralPath "Env:$key") { Remove-Item -LiteralPath "Env:$key" }
        if (Test-Path -LiteralPath "Env:$key") { throw "Failed to unset $key" }
    }
    $env:WANG_PACKET_TEST_DIR = $work
    $env:CARGO_TARGET_DIR = if ($TargetDirectory) { [IO.Path]::GetFullPath($TargetDirectory) } else { "$root/target/private-invocation-packets" }
    $null = RunBounded 'adapter' $cl ($flags + @($fixture,"/Fo$work/probe.obj")) 45000
    $null = RunBounded 'types' $cl ($flags + $typeFlags + @("$source/runtime_types.c","/Fo$work/types.obj")) 60000
    $null = RunBounded 'stack' $ml @('/nologo','/c',"/Fo$work/stack.obj","$source/chkstk.asm") 30000
    $filter = 'linker::invocation_packets::self_link_invocation_packets'
    $result = RunBounded 'self-link' $cargo @('test','--locked','--offline','-j2','-p','wang-aot',
        '--lib',$filter,'--','--exact','--ignored','--test-threads=1') 450000
    if ($result.Out -notmatch '1 passed; 0 failed') { throw "Missing private linker proof: $($result.Out)" }

    $row = "`u{001e}wang-test/1`ntest "
    $failed = "${row}a_case ... FAILED`n"
    $passed = "${row}a_case ... ok`n"
    CheckImage I init 1 $failed "capture primary`n"
    CheckImage P partial 1 $failed "capture primary`n"
    CheckImage C body 1 $failed "cannot allocate Task invocation packet`n"
    CheckImage N body 1 $failed "cannot allocate Task receipt`n"
    CheckImage R body 0 "failed receipt`n$passed" ''
    CheckImage T body 0 "failed receipt`n$passed" ''
    CheckImage K body 0 "cancelled`n$passed" ''
    CheckImage O body 0 "7`n8`n9`n10`njoined`n$passed" ''
    CheckImage M mixed 0 "-3`n9`n7`n7`n$passed" ''
    CheckImage D overlap 0 $passed ''
    CheckImage Z empty 0 "zero`n$passed" ''
    $receipts = @(Get-ChildItem -LiteralPath $work -File -Filter '*.log')
    if ($receipts.Count -ne 15) { throw 'Expected 15 individually reaped Jobs.' }
    foreach ($file in $receipts) {
        if ((Get-Content $file.FullName -Raw) -notmatch 'Reaped PID [0-9]+ JobActive=0') {
            throw "Unverified Job: $file"
        }
    }
    "Unchanged production asset: $baseline"
    Get-ChildItem -Path "$work/*.obj","$work/*.exe" | Get-FileHash | ForEach-Object { "$($_.Hash) $($_.Path)" }
} finally {
    foreach ($key in $save.Keys) {
        if ($null -ne $save[$key]) { [Environment]::SetEnvironmentVariable($key,$save[$key]) }
        elseif (Test-Path -LiteralPath "Env:$key") { Remove-Item -LiteralPath "Env:$key" }
    }
    if ((Get-FileHash $asset).Hash -ne $baseline) { throw 'Production runtime asset changed.' }
}
