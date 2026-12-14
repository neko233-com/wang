param([string]$WangBin = "")

# Stage-2/3 fixed-point gate for the pure-Wang subset interpreter.
# Parsing the subset interpreter is not compiling it. This gate verifies:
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
$WangBin = (Resolve-Path -LiteralPath $WangBin -ErrorAction Stop).Path

$fail = 0
function Report($ok, $msg) {
    if ($ok) { Write-Output "PASS $msg" } else { Write-Output "FAIL $msg"; $script:fail += 1 }
}

# Build stage 2 (native AOT of the interpreter) into a fresh temp directory.
$stage2Dir = [IO.Directory]::CreateTempSubdirectory("wang-selfhost-").FullName
try {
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

foreach ($case in @(
    @{ source='let x = 1; x = 2;'; error='immutable binding' }
    @{ source='var x = 9; x %= 0;'; error='division by zero' }
    @{ source='fn bad() { break; } while (1) { bad(); }'; error='loop control outside loop' }
    @{ source='continue;'; error='loop control outside loop' }
)) {
    # fs.read_text is sandboxed at the process working directory.
    Push-Location $stage2Dir
    try {
        Set-Content -LiteralPath invalid.wang -Value $case.source
        $message = & $stage2 invalid.wang 2>&1
        $nativeOk = $LASTEXITCODE -eq 1 -and ($message -join ' ') -match $case.error
        $message = & $WangBin run (Join-Path $repo 'selfhost/main.wang') -- invalid.wang 2>&1
        $vmOk = $LASTEXITCODE -eq 1 -and ($message -join ' ') -match $case.error
        Report ($nativeOk -and $vmOk) "rejected: $($case.source)"
    } finally { Pop-Location }
}

$parseDir = Join-Path $stage2Dir 'parse'
$files = 'lexer','parser','eval','modules','main','parse_only','compile','front/graph','front/symbols','front/ir','front/check','back/c','front/intrinsics','back/runtime','front/manifest','back/json','back/codec','back/network','back/server','back/parallel','back/host','back/process','back/logging','back/foreign','back/ownership' |
    ForEach-Object { "selfhost/$_.wang" }
& $WangBin build-bin selfhost/parse_only.wang --backend native --no-plugins -o $parseDir
if ($LASTEXITCODE) { throw 'native self-parser build failed' }
& $WangBin run selfhost/parse_only.wang -- @files >"$stage2Dir/vm.txt"
$vmOk = $LASTEXITCODE -eq 0
& "$parseDir/parse_only.exe" @files >"$stage2Dir/native.txt"
$nativeOk = $LASTEXITCODE -eq 0
$lines = @(Get-Content -LiteralPath "$stage2Dir/vm.txt")
$same = (Get-FileHash "$stage2Dir/vm.txt").Hash -eq (Get-FileHash "$stage2Dir/native.txt").Hash
$matched = $lines.Count -eq $files.Count
for ($i = 0; $i -lt $files.Count -and $matched; $i++) {
    $matched = $lines[$i].StartsWith("parse_only $($files[$i]) tokens=")
}
Report ($vmOk -and $nativeOk -and $same -and $matched) "$($files.Count) self-parse summaries match byte for byte"
Write-Output "Self-parse SHA256: $((Get-FileHash "$stage2Dir/vm.txt").Hash)"

$graph = Join-Path $repo 'selfhost/front/graph.wang'
& $WangBin build-bin $graph --backend native --no-plugins -o $stage2Dir
if ($LASTEXITCODE) { throw 'native module graph build failed' }
$graphBin = Join-Path $stage2Dir 'graph.exe'
$expectedGraph = 'lexer','parser','eval','modules','main' | ForEach-Object { Join-Path $repo "selfhost/$_.wang" }
$vmGraph = & $WangBin run $graph -- selfhost/main.wang
$vmOk = $LASTEXITCODE -eq 0 -and ($vmGraph -join '|') -ceq ($expectedGraph -join '|')
$nativeGraph = & $graphBin selfhost/main.wang
Report ($vmOk -and $LASTEXITCODE -eq 0 -and ($nativeGraph -join '|') -ceq ($expectedGraph -join '|')) 'dependency-first graph of selfhost/main.wang'
Push-Location $stage2Dir
try {
    Set-Content -LiteralPath other.wang -Value 'import "./entry.wang";'
    foreach ($case in @(
        @{ source='import "other.wang";'; error='import cycle: .*entry\.wang -> .*other\.wang -> .*entry\.wang' }
        @{ source='import fs; import "other.wang" as fs;'; error='duplicate import alias fs' }
        @{ source='import "not-valid.wang";'; error='invalid import alias not-valid' }
        @{ source='import "missing.wang";'; error='NotFound' }
    )) {
        Set-Content -LiteralPath entry.wang -Value $case.source
        $message = & $graphBin entry.wang 2>&1
        $nativeOk = $LASTEXITCODE -eq 1 -and ($message -join ' ') -match $case.error
        $message = & $WangBin run $graph -- entry.wang 2>&1
        $vmOk = $LASTEXITCODE -eq 1 -and ($message -join ' ') -match $case.error
        Report ($nativeOk -and $vmOk) "graph rejected: $($case.source)"
    }
} finally { Pop-Location }
Write-Output "Compiler rebuild is a separate gate: compile.ps1 (three generations)."
if ($fail -eq 0) { Write-Output "stage_fixedpoint gate: PASS"; exit 0 }
Write-Output "stage_fixedpoint gate: FAIL ($fail)"
exit 1
} finally {
    $parent = [IO.Path]::TrimEndingDirectorySeparator([IO.Path]::GetTempPath())
    if ((Split-Path $stage2Dir -Parent) -eq $parent -and (Split-Path $stage2Dir -Leaf) -like 'wang-selfhost-*') {
        Remove-Item -LiteralPath $stage2Dir -Recurse -Force
    }
}
