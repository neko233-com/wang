#requires -Version 7.5
[CmdletBinding()]
param(
    [string]$Wang = $(if ($IsWindows) { './target/debug/wang.exe' } elseif (Test-Path './target/aarch64-apple-darwin/debug/wang') { './target/aarch64-apple-darwin/debug/wang' } else { './target/debug/wang' }),
    [ValidateSet('vm','native','aot')][string]$Mode = 'vm',
    [string]$Only,
    # An independent checkout directory can be shared by feature worktrees.
    [string]$LibraryRoot
)
$ErrorActionPreference = 'Stop'
$PSNativeCommandUseErrorActionPreference = $true
$root = Split-Path -Parent $PSScriptRoot
if (!$LibraryRoot) { $LibraryRoot = Join-Path $root 'libraries' }
$LibraryRoot = (Resolve-Path -LiteralPath $LibraryRoot).Path
$cli = (Resolve-Path -LiteralPath $Wang).Path
$catalog = Get-Content -Raw -LiteralPath "$root/libraries/libraries.json" | ConvertFrom-Json
$entries = @($catalog.libraries)
if (!$entries.Count) { throw 'Empty library catalog' }
$seen = [Collections.Generic.HashSet[string]]::new([StringComparer]::OrdinalIgnoreCase)
foreach ($row in $entries) {
    if ($row.name -cnotmatch '^wang-[a-z0-9-]+$' -or $row.path -cne "libraries/$($row.name)" -or !$seen.Add($row.name)) {
        throw "Invalid or duplicate library: $($row.name)"
    }
}
$scope = 'catalog'
if ($PSBoundParameters.ContainsKey('Only')) {
    $scope = 'selected'
    $names = $Only.Split(',').Trim()
    foreach ($item in $names) {
        if (!$seen.Contains($item)) { throw "Unknown library: $item" }
    }
    $entries = @($entries | Where-Object { $_.name -in $names })
}
function Test-Suite([string]$Tests) {
    $flags = @('--strict','-q','-j','4')
    if ($Mode -eq 'native') { $flags += '--native' }
    $lines = & $cli test $Tests @flags
    $lines | Write-Host
    $summary = if ($Mode -eq 'native') { '^native: [1-9]\d* passed, 0 failed, 0 unsupported,' }
               else { '^result: [1-9]\d* passed, \d+ skipped, 0 failed,' }
    if (!($lines -match $summary)) { throw "Missing non-empty passing $Mode result" }
}
function Test-Smoke([string]$Tests) {
    $entry = "$Tests/smoke.wang"
    if (!(Test-Path -LiteralPath $entry -PathType Leaf)) {
        $entry = "$Tests/smoke"
        if (!(Test-Path -LiteralPath $entry -PathType Container)) { throw 'Missing smoke entry' }
    }
    $work = [IO.Directory]::CreateTempSubdirectory('wang-lib-smoke-')
    try {
        $dir = $work.FullName
        & $cli run $entry > "$dir/ref.txt"
        & $cli build $entry -o "$dir/bin"
        # Package builds may name the executable after the package rather than the entry file.
        $bins = @(Get-ChildItem -LiteralPath "$dir/bin" -File | Where-Object {
            if ($IsWindows) { $_.Extension -eq '.exe' }
            else { $_.UnixFileMode -band [IO.UnixFileMode]::UserExecute -and !$_.Extension }
        })
        if ($bins.Count -ne 1) { throw "Expected one fresh executable, got $($bins.Count)" }
        & $bins[0].FullName > "$dir/aot.txt"
        if ((Get-FileHash "$dir/ref.txt").Hash -cne (Get-FileHash "$dir/aot.txt").Hash) {
            throw 'Smoke stdout differs between VM and Cranelift'
        }
    } finally {
        $parent = [IO.Path]::TrimEndingDirectorySeparator([IO.Path]::GetTempPath())
        if (!$work.LinkType -and $work.Name -like 'wang-lib-smoke-*' -and
            (Split-Path $work.FullName -Parent) -ceq $parent -and
            (Resolve-Path -LiteralPath $work.FullName).Path -ceq $work.FullName) {
            Remove-Item -LiteralPath $work.FullName -Recurse -Force
        }
    }
}
$passed = 0
$missing = 0
$failed = 0
Push-Location -LiteralPath $root
try {
    foreach ($row in $entries) {
        $path = Join-Path $LibraryRoot $row.name
        if (!(Test-Path -LiteralPath $path -PathType Container)) {
            Write-Output "MISSING $path"
            $missing++
            continue
        }
        try {
            if (!(Test-Path -LiteralPath "$path/.git") -or !(Test-Path -LiteralPath "$path/wang.toml" -PathType Leaf)) {
                throw 'Expected an independent Git checkout and wang.toml'
            }
            if ($Mode -eq 'aot') { Test-Smoke "$path/tests" }
            else { Test-Suite "$path/tests" }
            Write-Output "PASS $path ($Mode)"
            $passed++
        } catch {
            Write-Output "FAIL $path ($Mode): $($_.Exception.Message)"
            $failed++
        }
    }
} finally {
    Pop-Location
}
Write-Output "$Mode $scope : $passed passed, $failed failed, $missing missing, $($entries.Count) total"
if ($failed -or $missing -or !$passed) { exit 1 }
