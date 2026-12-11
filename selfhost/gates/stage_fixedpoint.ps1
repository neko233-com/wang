param([string]$WangBin = "")

# Stage-2/3 fixed-point gate for the pure-Wang subset interpreter.
# Deliberately NOT a compiler self-hosting claim: the subset cannot parse the
# interpreter's own full-Wang source, so a true stage-N compiler fixed point is
# [blocked]. What this gate verifies:
#   FP-1 (bootstrap identity): the Rust-hosted interpreter (stage 1) and the
#        native AOT binary of the same interpreter (stage 2) agree with the
#        full-Wang host program and with expected.txt on every golden case.
#   FP-2 (meta-interpretation identity): case10_meta_interp is itself an
#        interpreter written IN the subset language; stage 1 and stage 2 both
#        produce its result, so interpretation is stable across one extra layer.

$ErrorActionPreference = "Continue"
$repo = Split-Path -Parent (Split-Path -Parent $PSScriptRoot)
if ($WangBin -eq "") { $WangBin = Join-Path $repo "target\debug\wang.exe" }
Set-Location $repo

$fail = 0
function Report($ok, $msg) {
    if ($ok) { Write-Output "PASS $msg" } else { Write-Output "FAIL $msg"; $script:fail += 1 }
}

# Build stage 2 (native AOT of the interpreter) into a fresh temp directory.
$stage2Dir = Join-Path $env:TEMP "opencode\selfhost-stage-fixedpoint"
if (Test-Path $stage2Dir) { Remove-Item -Recurse -Force $stage2Dir }
New-Item -ItemType Directory -Path $stage2Dir -Force | Out-Null
$build = & $WangBin build-bin "selfhost\main.wang" --backend native --no-plugins -o $stage2Dir 2>&1
$exe = @(Get-ChildItem -Path $stage2Dir -Recurse -Filter *.exe -ErrorAction SilentlyContinue | Select-Object -First 1)
Report ($LASTEXITCODE -eq 0 -and $exe.Count -eq 1) "stage2 native AOT build [$($build -join ' | ')]"
if ($exe.Count -ne 1) { Write-Output "stage_fixedpoint gate: FAIL (no native binary)"; exit 1 }
$stage2 = $exe[0].FullName

$casesRoot = Join-Path $PSScriptRoot "..\cases"
$dirs = @(Get-ChildItem -Directory $casesRoot | Sort-Object Name)
$fp1 = 0
$metaOk = $false
foreach ($d in $dirs) {
    $expected = (Get-Content (Join-Path $d.FullName "expected.txt") -Raw).Trim()
    $inputRel = "selfhost/cases/$($d.Name)/input.wang"
    $hostRel  = "selfhost/cases/$($d.Name)/host.wang"

    $s1Out = & $WangBin run "selfhost\main.wang" -- $inputRel 2>&1
    $s1Code = $LASTEXITCODE
    $s2Out = & $stage2 $inputRel 2>&1
    $s2Code = $LASTEXITCODE
    $hOut = & $WangBin run $hostRel 2>&1
    $hCode = $LASTEXITCODE

    $s1 = ($s1Out -join "`n").Trim()
    $s2 = ($s2Out -join "`n").Trim()
    $hText = ($hOut -join "`n").Trim()
    $ok = ($s1Code -eq 0) -and ($s2Code -eq 0) -and ($hCode -eq 0) -and
          ($s1 -eq $expected) -and ($s2 -eq $expected) -and ($hText -eq $expected)
    if ($ok) {
        $fp1 += 1
        Write-Output "PASS $($d.Name) stage1=$s1 stage2=$s2 host=$hText expected=$expected"
    } else {
        $fail += 1
        Write-Output "FAIL $($d.Name) stage1=$s1($s1Code) stage2=$s2($s2Code) host=$hText($hCode) expected=$expected"
    }
    if ($d.Name -eq "case10_meta_interp" -and $ok) { $metaOk = $true }
}
Report ($fp1 -eq $dirs.Count) "FP-1 bootstrap identity: $fp1/$($dirs.Count) cases stage1==stage2==host==expected"

# FP-2: one extra interpretation layer must not change the observable result.
# case10_meta_interp is a subset program that decodes and executes a tape of
# core instructions; both stages must agree on its value (14).
$metaIn = "selfhost/cases/case10_meta_interp/input.wang"
$a = & $stage2 $metaIn 2>&1
$b = & $stage2 $metaIn 2>&1
Report ($metaOk -and (($a -join "`n").Trim() -eq ($b -join "`n").Trim()) -and (($a -join "`n").Trim() -eq "14")) "FP-2 meta-interpretation identity + double run [$(($a -join '|').Trim())]"

Write-Output "BLOCKED (not claimed):"
Write-Output "  true compiler self-hosting / stage-N bit-identical rebuild: the subset grammar has no full-Wang syntax (imports, structs, var, List), so it cannot parse selfhost/*.wang itself -> [blocked] by language mismatch, not by this gate."
if ($fail -eq 0) { Write-Output "stage_fixedpoint gate: PASS"; exit 0 }
Write-Output "stage_fixedpoint gate: FAIL ($fail)"
exit 1