param([string]$WangBin = "")

# Gate: selfhost interpreter uses only local state / explicit Map; no global
# var, no dependence on AOT-global persistence. Fails loud on any regression.

$ErrorActionPreference = "Stop"
$selfhostDir = Split-Path -Parent $PSScriptRoot
$repo = Split-Path -Parent $selfhostDir
if ($WangBin -eq "") { $WangBin = Join-Path $repo "target\debug\wang.exe" }
Set-Location $repo

$fail = 0
function Report($ok, $msg) {
    if ($ok) { Write-Output "PASS $msg" } else { Write-Output "FAIL $msg"; $script:fail += 1 }
}

# 1. static evidence: no top-level mutable/global binding in the interpreter.
$bad = @()
foreach ($f in Get-ChildItem (Join-Path $selfhostDir "*.wang") -File | Sort-Object Name) {
    $i = 0
    foreach ($line in (Get-Content $f.FullName)) {
        $i += 1
        if ($line -match '^(var|let)\s') { $bad += "$($f.Name):$i $line" }
    }
}
Report ($bad.Count -eq 0) "no top-level var/let in selfhost/*.wang ($($bad -join '; '))"

# 2. check + both Wang test suites.
$check = & $WangBin check selfhost\main.wang 2>&1
Report ($LASTEXITCODE -eq 0) "wang check selfhost/main.wang [$check]"

foreach ($suite in @("tests\selfhost_gate.test.wang", "tests\selfhost_extended.test.wang")) {
    foreach ($mode in @(@(), @("--native"))) {
        $out = & $WangBin test $suite -j 1 @mode 2>&1
        $code = $LASTEXITCODE
        $tag = if ($mode.Length -eq 0) { "interp" } else { "native" }
        Report ($code -eq 0) "wang test $suite -j 1 $tag [$($out -join ' | ')]"
    }
}

# 3. AOT evidence: the same interpreter source builds natively and produces
#    byte-identical stdout across repeated fresh processes and across the
#    interpreter itself. No global lazy init / persisted state is involved.
$outDir = Join-Path $env:TEMP "selfhost-zero-gc-aot"
Remove-Item -Recurse -Force -ErrorAction SilentlyContinue $outDir
New-Item -ItemType Directory -Force -Path $outDir | Out-Null
$build = & $WangBin build-bin selfhost\main.wang -o $outDir --backend native --no-plugins 2>&1
Report ($LASTEXITCODE -eq 0) "build-bin selfhost/main.wang --backend native --no-plugins [$($build -join ' | ')]"

$exe = Join-Path $outDir "main.exe"
$cases = @("case1_arith", "case5_ifelse", "case6_while", "case7_func", "case8_nested_call", "case9_module")
foreach ($c in $cases) {
    $inputRel = "selfhost/cases/$c/input.wang"
    $expected = (Get-Content (Join-Path $repo "selfhost\cases\$c\expected.txt") -Raw).Trim()
    $runs = @()
    for ($k = 0; $k -lt 3; $k++) {
        $r = & $exe $inputRel 2>&1
        $runs += (($r -join "`n").Trim())
    }
    $interp = ((& $WangBin run selfhost\main.wang -- $inputRel 2>&1) -join "`n").Trim()
    $stable = ($runs[0] -eq $expected) -and ($runs[1] -eq $expected) -and ($runs[2] -eq $expected) -and ($interp -eq $expected)
    Report $stable "native x3 + interp agree on $c (expected=$expected native=$($runs[0]) interp=$interp)"
}

Write-Output "zero-gc gate: $(if ($fail -eq 0) { 'PASS' } else { "FAIL ($fail)" })"
if ($fail -gt 0) { exit 1 }
exit 0