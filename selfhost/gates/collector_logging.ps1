param([string]$WangBin = "")

# Read-only survey gate: collector split + logging status. No crates edits.
# Records current observable state; unimplemented long-term items are NOT
# claimed as verified.

$ErrorActionPreference = "Continue"
$repo = Split-Path -Parent (Split-Path -Parent $PSScriptRoot)
if ($WangBin -eq "") { $WangBin = Join-Path $repo "target\debug\wang.exe" }
Set-Location $repo

$fail = 0
function Report($ok, $msg) {
    if ($ok) { Write-Output "PASS $msg" } else { Write-Output "FAIL $msg"; $script:fail += 1 }
}

# Collector removal: legacy symbols must not reappear anywhere under crates/.
$pattern = 'collect_cycles|w_gc_collect|WHeapRegistry|w_track_array|w_track_object|gc\.collect|ALLOCATED|GC_THRESHOLD'
$hits = @(rg -n $pattern crates 2>$null)
Report ($hits.Count -eq 0) "legacy collector symbols absent from crates/ ($($hits.Count) hits)"

# Current model: Rc<RefCell<...>> containers, passive HEAP weak slots only.
$value = Get-Content crates\wang-core\src\value.rs -Raw
Report ($value -match 'Rc<RefCell<Vec<Value>>>' -and $value -match 'Weak') "value.rs: Rc<RefCell<..>> containers + weak diagnostic registry"

# Runnable behaviour evidence: gc.wang interpreter parity smoke.
$gc = & $WangBin run examples\gc.wang 2>&1
Report ($LASTEXITCODE -eq 0 -and ($gc -join " ") -match 'reachable children=1') "wang run examples/gc.wang [$($gc -join ' | ')]"

# Logging: interpreter and native both run the stdlib suite.
foreach ($mode in @(@(), @("--native"))) {
    $out = & $WangBin test crates\wang-core\stdlib\tests\log.test.wang -j 1 @mode 2>&1
    $tag = if ($mode.Length -eq 0) { "interp" } else { "native" }
    Report ($LASTEXITCODE -eq 0) "log.test.wang $tag [$($out -join ' | ')]"
}

Write-Output "GAPS (read-only):"
Write-Output "  collector: cycle collection removed ([removed]); cycles are leak-by-design until ownership/arena S1/S2/S3 -> [planned]/unverified"
Write-Output "  logging: info_fields/event key order not preserved (serde_json::Map / std::map sorted) -> [partial]"
Write-Output "  logging: native wang_log_record has no fields object; info_fields/event native -> [planned]"
if ($fail -eq 0) {
    Write-Output "collector_logging gate: PASS (current state only)"
    exit 0
}
Write-Output "collector_logging gate: FAIL ($fail)"
exit 1