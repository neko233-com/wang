param(
    [string]$Case = "",
    [string]$WangBin = ""
)

# Golden runner for the selfhost subset interpreter.
# For every case: selfhost output, Rust-host output and expected.txt
# must agree byte for byte after trimming trailing whitespace.

$ErrorActionPreference = "Stop"
$selfhostDir = $PSScriptRoot
$repo = Split-Path -Parent $selfhostDir
if ($WangBin -eq "") {
    $WangBin = Join-Path $repo "target\debug\wang.exe"
}
Set-Location $repo

$casesRoot = Join-Path $selfhostDir "cases"
$dirs = @(Get-ChildItem -Directory $casesRoot | Where-Object { $Case -eq "" -or $_.Name -eq $Case } | Sort-Object Name)
if ($dirs.Count -eq 0) {
    Write-Output "FAIL: no cases found under $casesRoot"
    exit 1
}

$failed = 0
foreach ($d in $dirs) {
    $expected = (Get-Content (Join-Path $d.FullName "expected.txt") -Raw).Trim()
    $inputRel = "selfhost/cases/$($d.Name)/input.wang"
    $hostRel = "selfhost/cases/$($d.Name)/host.wang"

    $shOut = & $WangBin run "selfhost/main.wang" -- $inputRel 2>&1
    $shCode = $LASTEXITCODE
    $hostOut = & $WangBin run $hostRel 2>&1
    $hostCode = $LASTEXITCODE

    $shText = ($shOut -join "\n").Trim()
    $hostText = ($hostOut -join "\n").Trim()
    $ok = ($shCode -eq 0) -and ($hostCode -eq 0) -and ($shText -eq $expected) -and ($hostText -eq $expected)
    if ($ok) {
        Write-Output "PASS $($d.Name) selfhost=$shText host=$hostText expected=$expected"
    } else {
        $failed += 1
        Write-Output "FAIL $($d.Name) selfhost=$shText (exit $shCode) host=$hostText (exit $hostCode) expected=$expected"
    }
}

$passed = $dirs.Count - $failed
Write-Output "result: $passed passed, $failed failed, $($dirs.Count) total"
if ($failed -gt 0) { exit 1 }
exit 0
