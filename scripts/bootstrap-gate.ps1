#requires -Version 5.1
<#
.SYNOPSIS
S5 bootstrap gate: run the golden corpus against a Wang compiler.

.DESCRIPTION
Default mode is the S5 self-host gate. It looks for a self-hosted Wang
compiler and reports SKIP (exit 2) when none exists, so a missing bootstrap
is never reported as PASS.

-Baseline runs the same golden corpus against the Rust-hosted compiler
(target/debug/wang.exe or target/release/wang.exe) to prove that the checked-in
expectations match the current reference implementation.

Expected output is compared after normalisation: CRLF -> LF, BOM removed,
the case directory becomes <case>, path separators inside <case> become '/',
and test durations "(N ms)" become "(<ms>)".

Exit codes: 0 = PASS, 1 = FAIL, 2 = SKIP (unless -AllowSkip).
#>
[CmdletBinding()]
param(
    [string]$WangBin,
    [switch]$Baseline,
    [switch]$AllowSkip,
    [string]$Case,
    [int]$TimeoutSec = 60
)

Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'

$repoRoot = Split-Path -Parent $PSScriptRoot
$goldenRoot = Join-Path $repoRoot 'tests/golden-bootstrap'
$casesRoot = Join-Path $goldenRoot 'cases'
$lf = [string][char]10
$crlf = [string][char]13 + $lf

function Resolve-CompilerPath {
    param([string]$Explicit, [switch]$BaselineMode)

    if ($Explicit) {
        if (-not (Test-Path -LiteralPath $Explicit -PathType Leaf)) {
            throw "compiler not found: $Explicit"
        }
        return (Resolve-Path -LiteralPath $Explicit).Path
    }

    $candidates = New-Object System.Collections.Generic.List[string]
    if ($BaselineMode) {
        if ($env:WANG_BIN) { $candidates.Add($env:WANG_BIN) }
        $candidates.Add((Join-Path $repoRoot 'target/debug/wang.exe'))
        $candidates.Add((Join-Path $repoRoot 'target/debug/wang'))
        $candidates.Add((Join-Path $repoRoot 'target/release/wang.exe'))
        $candidates.Add((Join-Path $repoRoot 'target/release/wang'))
    } else {
        if ($env:WANG_SELFHOST_BIN) { $candidates.Add($env:WANG_SELFHOST_BIN) }
        $candidates.Add((Join-Path $repoRoot 'build/selfhost/wang.exe'))
        $candidates.Add((Join-Path $repoRoot 'build/selfhost/wang'))
    }

    foreach ($candidate in $candidates) {
        if ($candidate -and (Test-Path -LiteralPath $candidate -PathType Leaf)) {
            return (Resolve-Path -LiteralPath $candidate).Path
        }
    }
    return $null
}

function Read-Utf8Text {
    param([string]$Path)
    if (-not (Test-Path -LiteralPath $Path -PathType Leaf)) {
        throw "missing expected output file: $Path"
    }
    return [IO.File]::ReadAllText($Path, [Text.Encoding]::UTF8)
}

function Normalize-Output {
    param([string]$Text, [string]$CaseDir)

    if ($null -eq $Text) { $Text = '' }
    if ($Text.Length -gt 0 -and $Text[0] -eq [char]0xFEFF) {
        $Text = $Text.Substring(1)
    }
    $Text = $Text.Replace($crlf, $lf)
    $Text = $Text.Replace('\\?\', '')
    $Text = $Text.Replace($CaseDir, '<case>')
    $Text = $Text.Replace($CaseDir.Replace('\', '/'), '<case>')
    $Text = $Text.Replace('<case>\', '<case>/')
    $Text = [regex]::Replace($Text, '\(\d+ ms\)', '(<ms>)')
    return $Text
}

function ConvertTo-ArgumentString {
    param([string[]]$Argv)

    $parts = @()
    foreach ($raw in $Argv) {
        $arg = [string]$raw
        if ($arg -match '[\s"]') {
            $parts += ('"' + ($arg -replace '"', '\"') + '"')
        } else {
            $parts += $arg
        }
    }
    return ($parts -join ' ')
}

function Invoke-Compiler {
    param(
        [string]$Exe,
        [string]$ArgumentString,
        [int]$TimeoutSeconds
    )

    $startInfo = New-Object System.Diagnostics.ProcessStartInfo
    $startInfo.FileName = $Exe
    $startInfo.Arguments = $ArgumentString
    $startInfo.UseShellExecute = $false
    $startInfo.RedirectStandardOutput = $true
    $startInfo.RedirectStandardError = $true
    $startInfo.CreateNoWindow = $true

    $process = New-Object System.Diagnostics.Process
    $process.StartInfo = $startInfo
    if (-not $process.Start()) {
        throw "failed to start compiler: $Exe"
    }
    $stdoutTask = $process.StandardOutput.ReadToEndAsync()
    $stderrTask = $process.StandardError.ReadToEndAsync()
    $timedOut = $false
    if (-not $process.WaitForExit($TimeoutSeconds * 1000)) {
        $timedOut = $true
        try { $process.Kill() } catch { }
        $process.WaitForExit()
    }
    $stdout = $stdoutTask.Result
    $stderr = $stderrTask.Result
    $exitCode = $null
    if (-not $timedOut) { $exitCode = $process.ExitCode }
    $process.Dispose()
    return [pscustomobject]@{
        Exit = $exitCode
        TimedOut = $timedOut
        Stdout = $stdout
        Stderr = $stderr
    }
}

function Write-TextDiff {
    param(
        [string]$Label,
        [string]$Expected,
        [string]$Actual
    )

    Write-Output ("  {0} differs (expected {1} char(s), got {2})" -f $Label, $Expected.Length, $Actual.Length)
    $expectedLines = $Expected -split '\n'
    $actualLines = $Actual -split '\n'
    $max = [Math]::Max($expectedLines.Count, $actualLines.Count)
    $shown = 0
    for ($i = 0; $i -lt $max; $i++) {
        $expectedLine = '<missing>'
        if ($i -lt $expectedLines.Count) { $expectedLine = $expectedLines[$i] }
        $actualLine = '<missing>'
        if ($i -lt $actualLines.Count) { $actualLine = $actualLines[$i] }
        if ($expectedLine -ne $actualLine) {
            Write-Output ("    line {0}:" -f ($i + 1))
            Write-Output ("      expected: {0}" -f $expectedLine)
            Write-Output ("      actual:   {0}" -f $actualLine)
            $shown++
            if ($shown -ge 5) {
                Write-Output '    ...'
                break
            }
        }
    }
}

# --- collect cases ---------------------------------------------------------

if (-not (Test-Path -LiteralPath $casesRoot -PathType Container)) {
    throw "golden case directory not found: $casesRoot"
}

$caseDirs = @(Get-ChildItem -LiteralPath $casesRoot -Directory | Sort-Object Name)
if ($Case) {
    $caseDirs = @($caseDirs | Where-Object { $_.Name -eq $Case })
    if ($caseDirs.Count -eq 0) {
        throw "no golden case named '$Case' under $casesRoot"
    }
}
if ($caseDirs.Count -eq 0) {
    throw "no golden cases under $casesRoot"
}

# --- resolve compiler ------------------------------------------------------

$compiler = Resolve-CompilerPath -Explicit $WangBin -BaselineMode:$Baseline

Write-Output 'S5 bootstrap gate'
if ($Baseline) {
    Write-Output 'mode: baseline (Rust-hosted compiler)'
} else {
    Write-Output 'mode: self-host (S5)'
}
if ($compiler) {
    Write-Output ("compiler: {0}" -f $compiler)
} else {
    Write-Output 'compiler: (not found)'
}
Write-Output ("cases: {0}" -f $caseDirs.Count)

if (-not $compiler) {
    Write-Output ''
    if ($Baseline) {
        Write-Output 'SKIP: no Rust-hosted compiler found.'
        Write-Output '  looked for: $env:WANG_BIN, target/debug/wang.exe, target/release/wang.exe'
        Write-Output '  build it with: cargo build'
    } else {
        Write-Output 'SKIP: S5 self-hosted compiler not found; golden cases were not run.'
        Write-Output '  looked for: $env:WANG_SELFHOST_BIN, build/selfhost/wang.exe, build/selfhost/wang'
        Write-Output '  use -Baseline to validate the golden corpus against the Rust-hosted compiler'
    }
    Write-Output 'result: SKIP'
    if ($AllowSkip) { exit 0 }
    exit 2
}

# --- run cases -------------------------------------------------------------

$passed = 0
$failed = 0
$invocations = 0

foreach ($caseDir in $caseDirs) {
    $specPath = Join-Path $caseDir.FullName 'expected.json'
    $spec = Read-Utf8Text -Path $specPath | ConvertFrom-Json
    $inputPath = Join-Path $caseDir.FullName $spec.input
    if (-not (Test-Path -LiteralPath $inputPath -PathType Leaf)) {
        throw "case '$($caseDir.Name)' input not found: $inputPath"
    }

    foreach ($inv in @($spec.invocations)) {
        $invocations++
        $label = "$($caseDir.Name)/$($inv.name)"
        $argv = @()
        foreach ($rawArg in $inv.args) {
            $argv += ([string]$rawArg).Replace('<input>', $inputPath)
        }

        $result = Invoke-Compiler -Exe $compiler -ArgumentString (ConvertTo-ArgumentString -Argv $argv) -TimeoutSeconds $TimeoutSec
        $actualStdout = Normalize-Output -Text $result.Stdout -CaseDir $caseDir.FullName
        $actualStderr = Normalize-Output -Text $result.Stderr -CaseDir $caseDir.FullName

        $expectedStdout = ''
        if ($null -ne $inv.stdout) { $expectedStdout = Normalize-Output -Text (Read-Utf8Text -Path (Join-Path $caseDir.FullName $inv.stdout)) -CaseDir $caseDir.FullName }
        $expectedStderr = ''
        if ($null -ne $inv.stderr) { $expectedStderr = Normalize-Output -Text (Read-Utf8Text -Path (Join-Path $caseDir.FullName $inv.stderr)) -CaseDir $caseDir.FullName }

        $ok = $true
        if ($result.TimedOut) {
            $ok = $false
        } elseif ($result.Exit -ne [int]$inv.exit) {
            $ok = $false
        }
        if ($actualStdout -ne $expectedStdout) { $ok = $false }
        if ($actualStderr -ne $expectedStderr) { $ok = $false }

        if ($ok) {
            Write-Output ("PASS {0}" -f $label)
            $passed++
        } else {
            Write-Output ("FAIL {0}" -f $label)
            if ($result.TimedOut) {
                Write-Output ("  timed out after {0}s" -f $TimeoutSec)
            } elseif ($result.Exit -ne [int]$inv.exit) {
                Write-Output ("  exit: expected {0}, got {1}" -f [int]$inv.exit, $result.Exit)
            }
            if ($actualStdout -ne $expectedStdout) { Write-TextDiff -Label 'stdout' -Expected $expectedStdout -Actual $actualStdout }
            if ($actualStderr -ne $expectedStderr) { Write-TextDiff -Label 'stderr' -Expected $expectedStderr -Actual $actualStderr }
            $failed++
        }
    }
}

Write-Output ''
Write-Output ("summary: {0} passed, {1} failed, {2} invocation(s), {3} case(s)" -f $passed, $failed, $invocations, $caseDirs.Count)
if ($failed -gt 0) {
    Write-Output 'result: FAIL'
    exit 1
}
Write-Output 'result: PASS'
exit 0
