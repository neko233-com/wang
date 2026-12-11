param([string]$WangBin = "")

# Gate: module gating / reachability prune capability. No crates are touched;
# this only drives the released CLI and records observable behaviour.

# Expected-failure commands write stderr; keep it non-terminating and judge
# them by exit code plus message content.
$ErrorActionPreference = "Continue"
$repo = Split-Path -Parent (Split-Path -Parent $PSScriptRoot)
if ($WangBin -eq "") { $WangBin = Join-Path $repo "target\debug\wang.exe" }
Set-Location $repo

$fail = 0
function Report($ok, $msg) {
    if ($ok) { Write-Output "PASS $msg" } else { Write-Output "FAIL $msg"; $script:fail += 1 }
}
function NewOut($name) {
    $p = Join-Path $env:TEMP $name
    Remove-Item -Recurse -Force -ErrorAction SilentlyContinue $p
    New-Item -ItemType Directory -Force -Path $p | Out-Null
    return $p
}

$demo = "selfhost\gates\prune_demo\src"
$keepDir = NewOut "selfhost-prune-keep"
$plainDir = NewOut "selfhost-prune-plain"
$keepExe = Join-Path $keepDir "prune_demo.exe"
$plainExe = Join-Path $plainDir "prune_demo.exe"

# Referenced module kept: os_user imports os -> 2 modules in the product.
$keep = & $WangBin build-bin "$demo\os_user.wang" -o $keepDir --backend native --no-plugins 2>&1
$keepCode = $LASTEXITCODE
Report ($keepCode -eq 0 -and ($keep -join " ") -match "2 module\(s\)") "referenced module kept: os_user builds, 2 module(s) [$($keep -join ' | ')]"

# Unreferenced / pruned module absent: main has no os reference and --prune=os
# still builds -> 1 module in the product.
$plain = & $WangBin build-bin "$demo\main.wang" -o $plainDir --backend native --no-plugins --prune=os 2>&1
$plainCode = $LASTEXITCODE
Report ($plainCode -eq 0 -and ($plain -join " ") -match "1 module\(s\)") "unreferenced module absent: main --prune=os builds, 1 module(s) [$($plain -join ' | ')]"

# Reachable reference to a pruned module must be a compile-time error, not a
# silent link or VM fallback.
$denied = & $WangBin build-bin "$demo\os_user.wang" -o $keepDir --backend native --no-plugins --prune=os 2>&1
$deniedCode = $LASTEXITCODE
Report ($deniedCode -ne 0 -and ($denied -join " ") -match "is pruned") "reachable pruned module refused: os_user --prune=os [$($denied -join ' | ')]"

# json is a builtin namespace: prune also refuses the reference explicitly.
$jsonDenied = & $WangBin build-bin "$demo\json_user.wang" -o $keepDir --backend native --no-plugins --prune=json 2>&1
$jsonCode = $LASTEXITCODE
Report ($jsonCode -ne 0 -and ($jsonDenied -join " ") -match "json.*pruned") "builtin namespace prune refused: json_user --prune=json [$($jsonDenied -join ' | ')]"

# Named profile denies a referenced builtin at check time (E_MODULE_DENIED).
$prof = & $WangBin check "$demo\json_user.wang" --profile nojson 2>&1
$profCode = $LASTEXITCODE
Report ($profCode -ne 0 -and ($prof -join " ") -match "E_MODULE_DENIED") "profile nojson rejects json.parse at check [$($prof -join ' | ')]"

# Same profile on a program without json still builds.
$okProf = & $WangBin build-bin "$demo\main.wang" -o $plainDir --backend native --no-plugins --profile nojson --prune=json 2>&1
Report ($LASTEXITCODE -eq 0) "profile nojson + --prune=json on plain program builds [$($okProf -join ' | ')]"

# Artifact-level evidence (partial by design): final PE has no Wang-side user
# symbol strings, so compare sizes only and mark symbol proof unverified.
$keepBytes = if (Test-Path $keepExe) { (Get-Item $keepExe).Length } else { 0 }
$plainBytes = if (Test-Path $plainExe) { (Get-Item $plainExe).Length } else { 0 }
Write-Output "artifact bytes: keep=$keepBytes plain(pruned)=$plainBytes delta=$($keepBytes - $plainBytes)"
Write-Output "UNVERIFIED symbol-level proof: Cranelift PE exposes no wang_m<id>_<fn> symbols; module-count + compile-time refusal are the verified evidence."

Write-Output "prune_modules gate: $(if ($fail -eq 0) { 'PASS' } else { "FAIL ($fail)" })"
if ($fail -gt 0) { exit 1 }
exit 0