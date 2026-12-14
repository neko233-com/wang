#requires -Version 7.4
# Win64 private CaseV1 source verification only; no public runner selection.
[CmdletBinding()]
param([string]$TargetDirectory)
$ErrorActionPreference = 'Stop'
if (!$IsWindows -or [Runtime.InteropServices.RuntimeInformation]::ProcessArchitecture -ne 'X64') {
    throw 'Requires Windows x64.'
}
$root = (Resolve-Path -LiteralPath "$PSScriptRoot/..").Path
$work = [IO.Directory]::CreateDirectory("$root/build/case-domains/$([guid]::NewGuid().ToString('N'))").FullName
"Private CaseV1 receipts: $work"

# Reuse only the reviewed process owners. Never evaluate either suite.
foreach ($lib in @(
    @{ Path='verify-windows-resumable-tasks.ps1'; Names=@('Initialize-ResumableJob','Get-ResumableLaunchMode','Launch','Stop-Child','Remaining-Ms') },
    @{ Path='verify-windows-invocation-packets.ps1'; Names=@('RunBounded') }
)) {
    $tokens = $null
    $errors = $null
    $ast = [Management.Automation.Language.Parser]::ParseFile(
        (Join-Path $PSScriptRoot $lib.Path), [ref]$tokens, [ref]$errors)
    if ($errors) { throw "Cannot parse $($lib.Path)" }
    foreach ($name in $lib.Names) {
        $fn = $ast.Find({
            param($node)
            $node -is [Management.Automation.Language.FunctionDefinitionAst] -and $node.Name -eq $name
        }, $true)
        if (!$fn) { throw "Missing bounded Job helper: $name" }
        . ([ScriptBlock]::Create($fn.Extent.Text))
    }
}
if ((Get-ResumableLaunchMode) -ne 'BeforeExecution') { throw 'Requires suspended process admission.' }

function CheckImage([string]$Mode, [string]$Image, [int]$Exit, [string]$Out, [string]$Err) {
    $env:WANG_CASE_V1_PROBE = $Mode
    $actual = RunBounded "image-$Mode" "$work/$Image.exe" @() 15000 $Exit
    if (![string]::Equals($actual.Out,$Out,[StringComparison]::Ordinal) -or
        ![string]::Equals($actual.Err,$Err,[StringComparison]::Ordinal)) {
        throw "Wrong CaseV1 output for $Mode : $($actual.Out) / $($actual.Err)"
    }
    "PASS $Image $Mode"
}

$cl = (Get-Command cl.exe -ErrorAction SilentlyContinue).Source
if (!$cl) {
    $cl = (Get-ChildItem "$env:ProgramFiles/Microsoft Visual Studio/2022/*/VC/Tools/MSVC/*/bin/Hostx64/x64/cl.exe" -File |
        Sort-Object FullName -Descending | Select-Object -First 1).FullName
}
if (!$cl) { throw 'Cannot find x64 cl.exe.' }
$ml = (Resolve-Path "$(Split-Path -Parent $cl)/ml64.exe").Path
$cargo = (Get-Command cargo.exe -ErrorAction Stop).Source
$asset = "$root/crates/wang-aot/assets/runtime-fs-x64-windows.obj"
$baseline = (Get-FileHash $asset).Hash
$source = "$root/crates/wang-aot/src"
$fixture = "$root/crates/wang-aot/tests/fixtures/case_domain_runtime.c"
$flags = @('/nologo','/O2','/Gy','/Gw','/GS-','/Zl','/Brepro','/TC','/c')
$save = @{}
foreach ($key in 'CL','_CL_','WANG_AOT_CC','WANG_AOT_MEMSTATS','WANG_CASE_TEST_DIR',
        'WANG_CASE_V1_PROBE','CARGO_TARGET_DIR','WANG_P01_TYPED_ASYNC','WANG_VM_ROOT_QUIESCENCE') {
    $save[$key] = [Environment]::GetEnvironmentVariable($key)
}
try {
    foreach ($key in $save.Keys) {
        if (Test-Path -LiteralPath "Env:$key") { Remove-Item -LiteralPath "Env:$key" }
        if (Test-Path -LiteralPath "Env:$key") { throw "Failed to unset $key" }
    }
    $env:WANG_CASE_TEST_DIR = $work
    $env:CARGO_TARGET_DIR = if ($TargetDirectory) { [IO.Path]::GetFullPath($TargetDirectory) } else { "$root/target/private-case-domains" }
    $base = @('test','--locked','--offline','-j2','-p','wang-aot','--lib')
    $result = RunBounded 'proof' $cargo ($base + @('linker::case_domains::win64_case_domain_','--','--test-threads=1')) 450000
    if ($result.Out -notmatch '2 passed; 0 failed') { throw "Missing codegen controls: $($result.Out)" }
    $null = RunBounded 'adapter' $cl ($flags + @($fixture,"/Fo$work/probe.obj")) 45000
    $null = RunBounded 'types' $cl ($flags + @('/DWANG_FREESTANDING',"$source/runtime_types.c","/Fo$work/types.obj")) 60000
    $null = RunBounded 'stack' $ml @('/nologo','/c',"/Fo$work/stack.obj","$source/chkstk.asm") 30000
    $result = RunBounded 'self-link' $cargo ($base + @('linker::case_domains::self_link_case_domains',
        '--','--exact','--ignored','--test-threads=1')) 450000
    if ($result.Out -notmatch '1 passed; 0 failed') { throw "Missing private linker proof: $($result.Out)" }

    $row = "`u{001e}wang-test/1`ntest "
    $failed = "${row}alpha ... FAILED`n"
    $passed = "${row}alpha ... ok`n"
    $next = "next case`n${row}beta ... ok`n"
    CheckImage I init 1 $failed "init primary`n"
    CheckImage L long 1 $failed ("left" + [char]0 + ('x' * 1100) + "`n")
    CheckImage F finite 0 "$passed$next" ''
    CheckImage D finite 0 "$passed$next" ''
    CheckImage T finite 0 "$passed$next" ''
    CheckImage N finite 1 "$failed$next" "cannot allocate Task receipt`n"
    CheckImage R receive 1 "$failed$next" "body primary`n"
    CheckImage S send 1 "$failed$next" "body primary`n"
    CheckImage U receive 1 "$failed$next" "body primary`n"
    CheckImage A finite 86 "`u{001e}wang-test-stop/1 0 admission`n" "native: case stopped: admission`n"
    CheckImage X receive 86 "$failed`u{001e}wang-test-stop/1 1 deadline`n" "body primary`nnative: case stopped: deadline`n"
    $receipts = @(Get-ChildItem -LiteralPath $work -File -Filter '*.log')
    if ($receipts.Count -ne 16) { throw 'Expected 16 individually reaped Jobs.' }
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
