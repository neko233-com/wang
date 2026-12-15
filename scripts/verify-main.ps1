#requires -Version 7.5
# Windows x64 offline foundation gate. Never fetch, push, create PRs, or publish.
[CmdletBinding()]
param(
    [ValidateRange(2, 64)][int]$Jobs = 8,
    [switch]$Stable,
    [switch]$Deep,
    [ValidateRange(1, 8)][int]$CargoJobs = 2
)
$ErrorActionPreference = 'Stop'
$PSNativeCommandUseErrorActionPreference = $true
if ($Deep -and !$Stable) { throw '-Deep requires -Stable.' }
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

# Hash the physical linker input, not just Git status. A release gate may
# reproduce the committed object; it may not bless new bytes.
function Assert-StableRuntimeObject([string]$ExpectedBlob, [string]$Phase) {
    $path = 'crates/wang-aot/assets/runtime-fs-x64-windows.obj'
    $entry = Get-Item -LiteralPath $path -Force -ErrorAction SilentlyContinue
    if ($entry -isnot [IO.FileInfo] -or ($entry.Attributes -band [IO.FileAttributes]::ReparsePoint)) {
        throw ('{0}: expected the candidate''s ordinary tracked Windows FS object.' -f $Phase)
    }
    $actualBlob = git hash-object --no-filters -- $path
    if ($LASTEXITCODE -ne 0 -or $actualBlob -cne $ExpectedBlob) {
        throw ('{0}: Windows FS runtime bytes differ from the committed candidate. Regenerate and verify in an isolated checkout, commit the measured object as a new candidate, then run the gate again.' -f $Phase)
    }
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

# VM reports path::name and a duration. Native -v reports bare names within
# file boundaries. Never deduplicate ambiguous labels or compare totals alone.
function Save-CaseManifest([string[]]$Lines, [int]$Passed, [int]$FileCount, [switch]$Native) {
    $mode = if ($Native) { 'native' } elseif ($Serial) { 'vm-serial' } else { 'vm' }
    $seen = [Collections.Generic.HashSet[string]]::new([StringComparer]::Ordinal)
    $files = [Collections.Generic.HashSet[string]]::new([StringComparer]::Ordinal)
    $ok = [Collections.Generic.HashSet[string]]::new([StringComparer]::Ordinal)
    $skips = [Collections.Generic.List[string]]::new()
    $current = ''
    $remaining = 0
    foreach ($line in $Lines) {
        if ($line -cmatch '^== (.+) ==$') {
            if ($remaining -ne 0) { throw "Incomplete $mode file: $current" }
            $path = [IO.Path]::GetFullPath($Matches[1], $caseRun.root)
            $current = [IO.Path]::GetRelativePath($caseRun.root, $path).Replace('\','/')
            if (!$caseRun.groups.Contains($current) -or !$files.Add($current)) {
                throw "Unexpected or duplicate $mode test file: $current"
            }
            $remaining = -1
            continue
        }
        if ($Native) {
            if (!($line -cmatch '^test ([^:\s]+) \.\.\. ok$')) { continue }
            $id = $current + '::' + $Matches[1]
            $skipped = $false
            # Native only emits headings for files with runnable tests.
            $remaining = 0
        } else {
            if ($remaining -eq -1) {
                if ($line -ceq "no tests in $current") {
                    $remaining = 0
                } elseif ($line -cmatch '^running ([1-9]\d*) test\(s\) with \d+ thread\(s\)$') {
                    $remaining = [int]$Matches[1]
                } else {
                    throw "Missing VM file count for $current"
                }
                continue
            }
            if (!($line -cmatch '^test (.+\.test\.wang)::([^:\s]+) \.\.\. (ok \(\d+ ms\)|skipped)$')) { continue }
            if (![string]::Equals($Matches[1], $current, [StringComparison]::Ordinal)) {
                throw "VM label outside its file: $line (expected $current)"
            }
            $id = $current + '::' + $Matches[2]
            $skipped = $Matches[3] -ceq 'skipped'
            if ($remaining -le 0) { throw "Excess VM result: $id" }
            $remaining--
        }
        if (!$current -or !$seen.Add($id)) { throw "Missing file or duplicate $mode case: $id" }
        if ($skipped) { $skips.Add($id) } else { [void]$ok.Add($id) }
    }
    if ($remaining -ne 0) { throw "Incomplete $mode file: $current" }
    [string[]]$ordered = @($ok)
    [Array]::Sort($ordered, [StringComparer]::Ordinal)
    [IO.File]::WriteAllLines("$($caseRun.dir)/$mode.txt", $ordered)
    if ($ok.Count -ne $Passed -or $files.Count -ne $FileCount) {
        throw "Incomplete $mode manifest: $($ok.Count)/$Passed passed, $($files.Count)/$FileCount files"
    }
    if (!$Native) {
        if (!$ok.SetEquals($caseRun.expected) -or !$caseRun.expectedSkips.SetEquals($skips)) {
            throw "$mode results differ from checked discovery (wang-tests/1)"
        }
        $skips.Sort([StringComparer]::Ordinal)
        [IO.File]::WriteAllLines("$($caseRun.dir)/skipped.txt", $skips.ToArray())
        if ($skips.Count -ne $counts.skipped) { throw 'Incomplete VM skip manifest' }
        $caseRun.vm = $ok
        return
    }
    if (!$ok.SetEquals($caseRun.vm)) {
        $missing = $caseRun.vm | Where-Object { !$ok.Contains($_) } | Select-Object -First 5
        $extra = $ok | Where-Object { !$caseRun.vm.Contains($_) } | Select-Object -First 5
        throw "VM/native case mismatch. Missing native: $missing; unexpected native: $extra"
    }
    $metadata = [ordered]@{
        format = 'wang-strict-cases/1'
        utc = [DateTime]::UtcNow.ToString('o')
        cli_sha256 = (Get-FileHash -LiteralPath $cli).Hash
        jobs = $Jobs
        discovered_files = $caseRun.groups.Count
        native_files = $files.Count
        passed_per_backend = $ok.Count
        vm_skipped = $counts.skipped
        serial_sha256 = if ($Deep) { (Get-FileHash -LiteralPath "$($caseRun.dir)/vm-serial.txt").Hash } else { $null }
        manifest_sha256 = (Get-FileHash -LiteralPath "$($caseRun.dir)/vm.txt").Hash
    }
    $metadata | ConvertTo-Json | Set-Content -LiteralPath "$($caseRun.dir)/metadata.json" -Encoding utf8
    Write-Host "Matched $($ok.Count) VM/native case identities in $($files.Count) runnable files."
}

$counts = @{}
function Suite([switch]$Native, [switch]$Serial) {
    if ($Serial) { $Jobs = 1 }
    $options = @('test', '.', '--strict', '-j', $Jobs)
    $pattern = '^result: ([1-9]\d*) passed, (\d+) skipped, 0 failed, (\d+) total$'
    if ($Native) {
        $options += '--native'
        $options += ($Stable ? '-v' : '-q')
        $pattern = '^native: ([1-9]\d*) passed, 0 failed, 0 unsupported, ([1-9]\d*) file\(s\)$'
    }
    # Keep stdout diagnostics even if a strict test exits non-zero.
    $PSNativeCommandUseErrorActionPreference = $false
    $output = @(& $cli @options)
    $output -cnotmatch '^(== |test .* \.\.\. ok(?: \(\d+ ms\))?$)' | Out-Host
    if ($LASTEXITCODE) { throw "Strict tests failed ($LASTEXITCODE): $options" }
    $summary = @($output -cmatch $pattern)
    if ($summary.Count -ne 1) { throw "Missing or invalid strict test summary: $options" }
    $fields = [regex]::Match($summary[0], $pattern).Groups
    $passed = [int]$fields[1].Value
    if ($Native) {
        if ($Stable) { Save-CaseManifest $output $passed ([int]$fields[2].Value) -Native }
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
        if ($Stable) {
            $counts.skipped = $skipped.Count
            Save-CaseManifest $output $passed $caseRun.groups.Count
        }
    }
}

$callerCargoJobs = $env:CARGO_BUILD_JOBS
Push-Location (Split-Path $PSScriptRoot -Parent)
try {
    $candidate = $null
    if ($Stable) {
        $candidate = git rev-parse --verify HEAD
        if ($candidate -cnotmatch '^[a-f0-9]{40}$' -or (git status --porcelain)) {
            throw 'Stable Windows verification requires a clean, committed Git checkout.'
        }
        $runtimePath = 'crates/wang-aot/assets/runtime-fs-x64-windows.obj'
        $candidateRuntimeBlob = git rev-parse --verify ('{0}:{1}' -f $candidate, $runtimePath)
        if ($LASTEXITCODE -ne 0 -or $candidateRuntimeBlob -cnotmatch '^[a-f0-9]{40}$') {
            throw 'Stable Windows verification requires a committed Windows FS runtime object.'
        }
        Assert-StableRuntimeObject $candidateRuntimeBlob 'Before regeneration'
        $env:WANG_AOT_CC = $null
        Write-Host "Windows stable candidate: $candidate"
    }
    $env:CARGO_NET_OFFLINE = 'true'
    # Direct steps also pass -j. The default reaches child scripts that call
    # Cargo themselves, such as the Deep input-robustness compile.
    $env:CARGO_BUILD_JOBS = [string]$CargoJobs
    $env:OPENSPEC_TELEMETRY = '0'
    $env:RUSTUP_TOOLCHAIN ??= 'stable-x86_64-pc-windows-msvc'
    $env:CARGO_PROFILE_DEV_DEBUG ??= '0'
    $env:CARGO_PROFILE_TEST_DEBUG ??= '0'
    Initialize-LocalTools
    $target = $env:CARGO_TARGET_DIR ?? 'target'
    Step 'OpenSpec' { openspec validate --all --strict --no-interactive }
    Step 'Windows runtime' { pwsh -NoProfile -File scripts/build-aot-runtime.ps1 -Force }
    if ($Stable) {
        Assert-StableRuntimeObject $candidateRuntimeBlob 'After regeneration, before Cargo'
        if ((git rev-parse --verify HEAD) -cne $candidate -or (git -c core.fsmonitor=false status --porcelain=v1 --untracked-files=no)) {
            throw 'Windows runtime regeneration changed the tracked candidate before Cargo. Inspect the isolated checkout; do not continue or reuse this run as Stable evidence.'
        }
    }
    Step 'Workspace check' { cargo check --workspace --all-targets --locked --offline -j $CargoJobs }
    Step 'Build CLI' { cargo build --workspace --locked --offline -j $CargoJobs }
    $cli = (Get-Item -LiteralPath (Join-Path $target 'debug/wang.exe')).FullName
    Step 'Capability docs' { pwsh -NoProfile -File scripts/check-capability-docs.ps1 -Wang $cli }
    Step 'Wang format' { & $cli format . --check }
    Step 'Rust tests' { cargo test --workspace --all-targets --locked --offline -j $CargoJobs }
    Step 'Rust doctests' { cargo test --workspace --doc --locked --offline -j $CargoJobs }
    if ($Stable) {
        Step 'Embedded COFF metadata' { python -B scripts/test_merge_chkstk.py }
        Step 'Windows self-linked player' { pwsh -NoProfile -File scripts/verify-windows-player.ps1 -Wang $cli }
    }
    if ($Stable) {
        $caseRun = @{
            root = $PWD.Path
            dir = [IO.Directory]::CreateDirectory("$PWD/build/stability/cases-$([guid]::NewGuid().ToString('N'))").FullName
            groups = [Collections.Generic.HashSet[string]]::new([StringComparer]::Ordinal)
        }
        Write-Host "Case manifests: $($caseRun.dir)"
        foreach ($group in (& $cli test . --list-groups)) {
            if (!$caseRun.groups.Add("$group.test.wang")) { throw "Duplicate group: $group" }
        }
    }
    if ($Stable) {
        Step 'Checked test discovery' {
            $manifest = "$($caseRun.dir)/discovery.json"
            & $cli test . --list --json > $manifest
            $doc = Get-Content -LiteralPath $manifest -Raw -Encoding utf8 | ConvertFrom-Json -AsHashtable
            if (!$doc.ok -or $doc.format -cne 'wang-tests/1' -or $doc.files -ne $caseRun.groups.Count -or
                $doc.total -ne $doc.tests.Count -or $doc.excluded.Count) {
                throw "Invalid discovery or excluded signatures: $manifest"
            }
            $caseRun.expected = [Collections.Generic.HashSet[string]]::new([StringComparer]::Ordinal)
            $caseRun.expectedSkips = [Collections.Generic.HashSet[string]]::new([StringComparer]::Ordinal)
            foreach ($item in $doc.tests) {
                $id = $item.file + '::' + $item.function
                $set = if ($item.skip_reason) { ,$caseRun.expectedSkips } else { ,$caseRun.expected }
                if (!$set.Add($id)) { throw "Duplicate test in discovery: $id" }
            }
            if ($caseRun.expected.Count -ne $doc.runnable -or $caseRun.expectedSkips.Count -ne $doc.skipped) {
                throw "Inconsistent discovery: $manifest"
            }
        }
        if ($Deep) { Step 'VM serial' { Suite -Serial } }
    }
    Step 'VM strict' { Suite }
    Step 'Native strict' { Suite -Native }
    if ($Stable) {
        if ($Deep) { Step 'Input robustness' { pwsh -NoProfile -File scripts/verify-input-robustness.ps1 } }
        Step 'Builtin fixtures' { pwsh -NoProfile -File scripts/generate-builtin-tests.ps1 -Check }
        Step 'README' { pwsh -NoProfile -File scripts/check-readmes.ps1 -Wang $cli }
        Step 'VM/native samples' { pwsh -NoProfile -File scripts/verify-aot.ps1 -Wang $cli }
        if ($Deep) { Step 'Repeated conformance' { pwsh -NoProfile -File scripts/verify-conformance.ps1 -Wang $cli -Jobs $Jobs } }
        Step 'Explicit hosted link' { pwsh -NoProfile -File scripts/verify-windows-hosted-link.ps1 -Wang $cli }
        $rounds = if ($Deep) { 5 } else { 1 }
        Step 'Resumable task phases' { pwsh -NoProfile -File scripts/verify-windows-resumable-tasks.ps1 -Wang $cli -Rounds $rounds }
        $embed = (Get-Item -LiteralPath (Join-Path $target 'debug/wang_embed.dll')).FullName
        Step '.NET hot reload' { pwsh -NoProfile -File tests/embed-dotnet-hot-reload.ps1 -Wang $cli -Embed $embed }
        Step 'Cross-process C records' { pwsh -NoProfile -File tests/embed-record-abi.ps1 -Wang $cli -Embed $embed }
        Step 'Native byte-window backing and allocation' {
            $fixture = (Resolve-Path 'crates/wang-aot/tests/fixtures/read_window_runtime.c').Path
            $exe = Join-Path $caseRun.dir 'read-window-runtime.exe'
            cl.exe /nologo /TC /W4 "/Fo$($caseRun.dir)/read-window-runtime.obj" "/Fe:$exe" $fixture
            & $exe
        }
        if ((git rev-parse --verify HEAD) -cne $candidate -or (git status --porcelain)) {
            throw 'The checkout changed during Windows stable verification.'
        }
        Assert-StableRuntimeObject $candidateRuntimeBlob 'At end of Stable'
        $result = [ordered]@{
            format='wang-local-ci/1'; commit=$candidate; platform='windows-amd64-msvc'
            scope='Stable'; cargo_jobs=$CargoJobs; jobs=$Jobs; deep=[bool]$Deep; cli_sha256=(Get-FileHash -LiteralPath $cli).Hash
            cases=[ordered]@{ passed_per_backend=$counts.vm; vm_expected_skipped=$counts.skipped; matched=$true; vm_serial_tested=[bool]$Deep }
            resumable_race_rounds=$rounds
            case_manifest_sha256=(Get-FileHash -LiteralPath "$($caseRun.dir)/vm.txt").Hash
            hosted_link=$true; resumable_tasks=$true; dotnet_hot_reload=$true; c_record_abi=$true; scoped_byte_window_abi=$true
            completed_utc=[DateTime]::UtcNow.ToString('o')
        }
        $result | ConvertTo-Json -Depth 4 | Set-Content -LiteralPath "$($caseRun.dir)/result.json" -Encoding utf8
    }
    Write-Host 'Local Windows x64 checks passed. No remote actions.'
} finally {
    $env:CARGO_BUILD_JOBS = $callerCargoJobs
    Pop-Location
}
