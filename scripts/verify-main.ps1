#requires -Version 7.5
# Windows x64 offline foundation gate. Never fetch, push, create PRs, or publish.
[CmdletBinding()]
param(
    [ValidateRange(2, 64)][int]$Jobs = 8,
    [switch]$Stable
)
$ErrorActionPreference = 'Stop'
$PSNativeCommandUseErrorActionPreference = $true
if (!$IsWindows -or [Runtime.InteropServices.RuntimeInformation]::ProcessArchitecture -ne 'X64') {
    throw 'Run the Windows x64 gate in a VS Developer pwsh with MSVC, Python and cached dependencies.'
}

function Step([string]$Name, [scriptblock]$Run) {
    Write-Host "==> $Name"
    $timer = [Diagnostics.Stopwatch]::StartNew()
    & $Run
    if ($LASTEXITCODE -ne 0) { throw "$Name failed ($LASTEXITCODE)" }
    Write-Host ('OK  {0} ({1:N1}s)' -f $Name, $timer.Elapsed.TotalSeconds)
}

# Respect an existing developer shell. An SDK cached as NuGet packages
# also works on machines with VS Build Tools but no system Windows Kits.
function Initialize-LocalTools {
    $python = (Get-Command python.exe -ErrorAction SilentlyContinue).Source
    if (!$python -or $python -like '*\Microsoft\WindowsApps\python.exe') {
        $bundled = [IO.Path]::GetFullPath("$PSHOME\..\..\python")
        if (!(Test-Path -LiteralPath "$bundled\python.exe")) { throw 'Python 3 is required on PATH.' }
        $env:PATH = "$bundled;$env:PATH"
    }
    if ($env:LIB -or $env:INCLUDE) { return }
    $packages = $env:NUGET_PACKAGES ?? "$HOME\.nuget\packages"
    $pair = Get-ChildItem "$packages\microsoft.windows.sdk.cpp" -Directory -ErrorAction SilentlyContinue |
        Where-Object { Test-Path "$packages\microsoft.windows.sdk.cpp.x64\$($_.Name)\c\um\x64\kernel32.lib" } |
        Sort-Object { $_.Name -as [version] } -Descending | Select-Object -First 1
    if (!$pair) { return }
    $vswhere = "${env:ProgramFiles(x86)}\Microsoft Visual Studio\Installer\vswhere.exe"
    if (!$env:WANG_MSVC -and (Test-Path -LiteralPath $vswhere)) {
        $env:WANG_MSVC = & $vswhere -latest -products '*' -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -property installationPath
    }
    if (!(Test-Path "$env:WANG_MSVC\VC\Tools\MSVC")) { return }
    $vc = (Get-ChildItem "$env:WANG_MSVC\VC\Tools\MSVC" -Directory |
        Sort-Object { $_.Name -as [version] } -Descending | Select-Object -First 1).FullName
    $sdk = "$($pair.FullName)\c"
    $inc = Get-ChildItem "$sdk\Include" -Directory | Sort-Object Name -Descending | Select-Object -First 1
    $lib = "$packages\microsoft.windows.sdk.cpp.x64\$($pair.Name)\c"
    $env:PATH = "$vc\bin\Hostx64\x64;$sdk\bin\$($inc.Name)\x64;$env:PATH"
    $env:LIB = "$vc\lib\x64;$lib\um\x64;$lib\ucrt\x64"
    $env:INCLUDE = "$vc\include;$inc\ucrt;$inc\um;$inc\shared;$inc\winrt"
}

$counts = @{}
function Suite([switch]$Native) {
    $options = @('test', '.', '--strict', '-j', $Jobs)
    $pattern = '^result: ([1-9]\d*) passed, (\d+) skipped, 0 failed, (\d+) total$'
    if ($Native) {
        $options += '--native', '-q'
        $pattern = '^native: ([1-9]\d*) passed, 0 failed, 0 unsupported, [1-9]\d* file\(s\)$'
    }
    # Keep stdout diagnostics even if a strict test exits non-zero.
    $PSNativeCommandUseErrorActionPreference = $false
    $output = @(& $cli @options)
    $output -cnotmatch '^(== |test .* \.\.\. ok \()' | Out-Host
    if ($LASTEXITCODE) { throw "Strict tests failed ($LASTEXITCODE): $options" }
    $summary = @($output -cmatch $pattern)
    if ($summary.Count -ne 1) { throw "Missing or invalid strict test summary: $options" }
    $fields = [regex]::Match($summary[0], $pattern).Groups
    $passed = [int]$fields[1].Value
    if ($Native) {
        if ($counts.vm -ne $passed) { throw 'VM/native pass counts differ' }
    } else {
        $counts.vm = $passed
        if ($passed + [int]$fields[2].Value -ne [int]$fields[3].Value) {
            throw "Inconsistent test counts: $summary"
        }
        $allowed = @(
            'examples/tests.test.wang::test_skipped'
            'tests/hosted-posix.test.wang::exec_preserves_argv_and_reads_both_streams'
            'tests/hosted-posix.test.wang::symlink_ancestor_cannot_redirect_reads'
            'tests/native-log.test.wang::utf8_log_path_rotates_by_bytes_without_splitting_records'
        )
        $skipped = @($output -cmatch '^test .* \.\.\. skipped$' -creplace '^test | \.\.\. skipped$', '')
        if ($skipped.Count -ne [int]$fields[2].Value -or (Compare-Object $allowed $skipped -CaseSensitive)) {
            throw "Unexpected Windows skip list: $skipped"
        }
    }
}

Push-Location (Split-Path $PSScriptRoot -Parent)
try {
    $env:CARGO_NET_OFFLINE = 'true'
    $env:OPENSPEC_TELEMETRY = '0'
    $env:RUSTUP_TOOLCHAIN ??= 'stable-x86_64-pc-windows-msvc'
    $env:CARGO_PROFILE_DEV_DEBUG ??= '0'
    $env:CARGO_PROFILE_TEST_DEBUG ??= '0'
    Initialize-LocalTools
    $target = $env:CARGO_TARGET_DIR ?? 'target'
    Step 'Windows runtime' { pwsh -NoProfile -File scripts/build-aot-runtime.ps1 -Force }
    Step 'Workspace check' { cargo check --workspace --all-targets --locked --offline }
    Step 'Build CLI' { cargo build --workspace --locked --offline }
    $cli = (Get-Item -LiteralPath (Join-Path $target 'debug/wang.exe')).FullName
    Step 'Rust tests' { cargo test --workspace --all-targets --locked --offline }
    Step 'Rust doctests' { cargo test --workspace --doc --locked --offline }
    Step 'OpenSpec' { openspec validate --all --strict --no-interactive }
    Step 'Wang format' { & $cli format . --check }
    Step 'VM strict' { Suite }
    Step 'Native strict' { Suite -Native }
    if ($Stable) {
        Step 'Builtin fixtures' { pwsh -NoProfile -File scripts/generate-builtin-tests.ps1 -Check }
        Step 'README' { pwsh -NoProfile -File scripts/check-readmes.ps1 -Wang $cli }
        Step 'VM/native samples' { pwsh -NoProfile -File scripts/verify-aot.ps1 -Wang $cli }
        Step 'Conformance' { pwsh -NoProfile -File scripts/verify-conformance.ps1 -Wang $cli -Jobs $Jobs }
    }
    Write-Host 'Local Windows x64 checks passed. No remote actions.'
} finally {
    Pop-Location
}
