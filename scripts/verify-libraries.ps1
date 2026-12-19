#requires -Version 7.5
[CmdletBinding()]
param(
    [string]$Wang = $(if ($IsWindows) { './target/debug/wang.exe' } elseif (Test-Path './target/aarch64-apple-darwin/debug/wang') { './target/aarch64-apple-darwin/debug/wang' } else { './target/debug/wang' }),
    [ValidateSet('vm','native','aot')][string]$Mode = 'vm',
    [string]$Only,
    # Independent per-library runs; 0 uses WANG_VERIFY_JOBS or WANG_BUILD_JOBS, then CPU count.
    [int]$Jobs = 0,
    # An independent checkout directory can be shared by feature worktrees.
    [string]$LibraryRoot,
    # Internal worker flags used by the parent process (Start-Process instead of ForEach-Object -Parallel,
    # which has been observed to deadlock after child processes exit on some PowerShell 7 builds).
    [switch]$Worker,
    [string]$WorkerName,
    [string]$ResultFile,
    [string]$ErrorLog
)
$ErrorActionPreference = 'Stop'
$PSNativeCommandUseErrorActionPreference = $true
$root = Split-Path -Parent $PSScriptRoot
if (!$LibraryRoot) { $LibraryRoot = Join-Path $root 'libraries' }
$LibraryRoot = (Resolve-Path -LiteralPath $LibraryRoot).Path
$cli = (Resolve-Path -LiteralPath $Wang).Path

function Invoke-LibraryCheck([string]$name) {
    $path = Join-Path $LibraryRoot $name
    Set-Location -LiteralPath $root
    if (!(Test-Path -LiteralPath $path -PathType Container)) {
        return [pscustomobject]@{ Name = $name; Path = $path; State = 'missing'; Log = ''; Error = ''; Msg = "MISSING $path" }
    }
    $log = ''
    try {
        if (!(Test-Path -LiteralPath "$path/.git") -or !(Test-Path -LiteralPath "$path/wang.toml" -PathType Leaf)) {
            throw 'Expected an independent Git checkout and wang.toml'
        }
        $tests = "$path/tests"
        if ($Mode -eq 'aot') {
            $entry = "$tests/smoke.wang"
            if (!(Test-Path -LiteralPath $entry -PathType Leaf)) {
                $entry = "$tests/smoke"
                if (!(Test-Path -LiteralPath $entry -PathType Container)) { throw 'Missing smoke entry' }
            }
            $work = [IO.Directory]::CreateTempSubdirectory('wang-lib-smoke-')
            try {
                $dir = $work.FullName
                & $cli run $entry > "$dir/ref.txt"
                & $cli build $entry -o "$dir/bin" *> $null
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
        } else {
            $flags = @('--strict','-q','-j','4')
            if ($Mode -eq 'native') { $flags += '--native' }
            $lines = & $cli test $tests @flags 2>&1
            $log = ($lines | Out-String)
            $summary = if ($Mode -eq 'native') { '^native: [1-9]\d* passed, 0 failed, 0 unsupported,' }
                       else { '^result: [1-9]\d* passed, \d+ skipped, 0 failed,' }
            if (!($lines -match $summary)) { throw "Missing non-empty passing $Mode result" }
        }
        return [pscustomobject]@{ Name = $name; Path = $path; State = 'pass'; Log = $log; Error = ''; Msg = "PASS $path ($Mode)" }
    } catch {
        $tail = ''
        if ($log) { $tail = (($log -split "`r?`n") | Where-Object { $_.Trim() } | Select-Object -Last 6) -join "`n" }
        $detail = $_.Exception.Message
        if ($tail) { $detail = "$detail`n$tail" }
        return [pscustomobject]@{ Name = $name; Path = $path; State = 'fail'; Log = $log; Error = $detail; Msg = "FAIL $path ($Mode): $detail" }
    }
}

if ($Worker) {
    $result = Invoke-LibraryCheck $WorkerName
    $result | ConvertTo-Json -Depth 5 | Set-Content -LiteralPath $ResultFile -Encoding UTF8
    exit 0
}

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
if ($Jobs -le 0) {
    $default = [Math]::Min(192, [Math]::Max(1, [Environment]::ProcessorCount * 2))
    $raw = if ($env:WANG_VERIFY_JOBS) { $env:WANG_VERIFY_JOBS } elseif ($env:WANG_BUILD_JOBS) { $env:WANG_BUILD_JOBS } else { [string]$default }
    if (![int]::TryParse($raw, [ref]$Jobs) -or $Jobs -le 0) { $Jobs = $default }
}
$limit = [Math]::Max(1, [Math]::Min([Math]::Min($Jobs, 192), $entries.Count))
$names = @($entries | ForEach-Object { $_.name })
$pwshPath = (Get-Process -Id $PID).Path
$temp = [IO.Directory]::CreateTempSubdirectory('wang-verify-')
$byName = @{}
try {
    for ($offset = 0; $offset -lt $names.Count; $offset += $limit) {
        $batch = @($names[$offset..([Math]::Min($offset + $limit, $names.Count) - 1)])
        $running = @()
        foreach ($name in $batch) {
            $resultFile = Join-Path $temp.FullName "$name.json"
            $outLog = Join-Path $temp.FullName "$name.out.log"
            $errLog = Join-Path $temp.FullName "$name.err.log"
            $args = @('-NoProfile','-File',$PSCommandPath,'-Worker','-WorkerName',$name,'-ResultFile',$resultFile,'-Mode',$Mode,'-Wang',$cli,'-LibraryRoot',$LibraryRoot)
            $proc = Start-Process -FilePath $pwshPath -ArgumentList $args -PassThru -RedirectStandardOutput $outLog -RedirectStandardError $errLog
            $running += [pscustomobject]@{ Name = $name; Proc = $proc; ResultFile = $resultFile; ErrLog = $errLog }
        }
        foreach ($item in $running) {
            $item.Proc.WaitForExit()
            if (Test-Path -LiteralPath $item.ResultFile) {
                $byName[$item.Name] = Get-Content -Raw -LiteralPath $item.ResultFile | ConvertFrom-Json
            } else {
                $err = if (Test-Path -LiteralPath $item.ErrLog) { (Get-Content -Raw -LiteralPath $item.ErrLog).Trim() } else { 'worker produced no result' }
                $byName[$item.Name] = [pscustomobject]@{ Name = $item.Name; Path = (Join-Path $LibraryRoot $item.Name); State = 'fail'; Log = ''; Error = $err; Msg = "FAIL $($item.Name) ($Mode): $err" }
            }
        }
    }
} finally {
    if ((Test-Path -LiteralPath $temp.FullName) -and $temp.Name -like 'wang-verify-*') {
        Remove-Item -LiteralPath $temp.FullName -Recurse -Force
    }
}
$passed = 0
$missing = 0
$failed = 0
foreach ($name in $names) {
    $item = $byName[$name]
    if ($item.Log) { Write-Host $item.Log.TrimEnd() }
    Write-Output $item.Msg
    switch ($item.State) {
        'pass' { $passed++ }
        'missing' { $missing++ }
        default { $failed++ }
    }
}
Write-Output "$Mode $scope : $passed passed, $failed failed, $missing missing, $($entries.Count) total (jobs=$limit)"
if ($failed -or $missing -or !$passed) { exit 1 }
