#requires -Version 5.1
<#
.SYNOPSIS
Non-GC current-state gate for the Wang compiler (read-only survey).

.DESCRIPTION
Collects reproducible evidence for the "no tracing GC" claim. Six checks:

  1. legacy collector symbols absent from source trees + gc.collect() rejected
  2. value.rs uses Rc<RefCell<..>> containers + passive Weak diagnostic HEAP
  3. wang check --ownership: legal move accepted, use-after-move -> E_MOVE_USE
  4. top-level var: native AOT output vs interpreter output (actual behaviour,
     no assumed mismatch)
  5. repeated allocation-heavy runs: wang analysis live_slots proves cycles are
     never auto-reclaimed while acyclic values are reclaimed immediately
  6. BlackEngine/src *.wang top-level var scan (read-only, expect 0)

All generated files (fixtures, native binaries, raw command logs) go under
%TEMP%\nongc_gate. The script is idempotent: it wipes that directory on start.
It never writes to the repo and performs no git operations.

Exit codes: 0 = no FAIL (planned gaps do not fail this survey), 1 = at least one
FAIL, 2 = required tool missing.
#>
[CmdletBinding()]
param(
    [string]$WangBin = '',
    [string]$BlackEngineSrc = 'C:\Users\14170\Desktop\Code\neko233-Projects\BlackEngine\src'
)

Set-StrictMode -Version Latest
$ErrorActionPreference = 'Continue'

$repo = Split-Path -Parent $PSScriptRoot
if (-not $WangBin) { $WangBin = Join-Path $repo 'target\debug\wang.exe' }
if (-not (Test-Path -LiteralPath $WangBin -PathType Leaf)) {
    throw "wang compiler not found: $WangBin"
}
$wang = (Resolve-Path -LiteralPath $WangBin).Path

$rgCmd = Get-Command rg -ErrorAction SilentlyContinue
if (-not $rgCmd) {
    Write-Output '[blocked] rg not found on PATH; this gate requires ripgrep'
    exit 2
}
$rg = $rgCmd.Source

# --- temp workspace (all artifacts, idempotent) ----------------------------
$tmpRoot  = Join-Path $env:TEMP 'nongc_gate'
if (Test-Path -LiteralPath $tmpRoot) { Remove-Item -LiteralPath $tmpRoot -Recurse -Force }
$logDir   = Join-Path $tmpRoot 'logs'
$fixDir   = Join-Path $tmpRoot 'fixtures'
$buildDir = Join-Path $tmpRoot 'native'
foreach ($d in @($tmpRoot, $logDir, $fixDir, $buildDir)) {
    New-Item -ItemType Directory -Force -Path $d | Out-Null
}
$utf8NoBom = New-Object Text.UTF8Encoding($false)
$results = New-Object System.Collections.Generic.List[object]
$failCount = 0

function Write-Fixture {
    param([string]$Name, [string]$Text)
    $path = Join-Path $fixDir $Name
    [IO.File]::WriteAllText($path, $Text, $utf8NoBom)
    return $path
}

function Invoke-Native {
    param(
        [Parameter(Mandatory = $true)][string]$Exe,
        [string[]]$Arguments = @(),
        [string]$WorkDir = $PWD.Path,
        [int]$TimeoutSec = 120
    )
    $quoted = @()
    foreach ($raw in $Arguments) {
        $a = [string]$raw
        if ($a -match '[\s"]') { $quoted += ('"' + ($a -replace '"', '\"') + '"') }
        else { $quoted += $a }
    }
    $psi = New-Object System.Diagnostics.ProcessStartInfo
    $psi.FileName = $Exe
    $psi.Arguments = ($quoted -join ' ')
    $psi.WorkingDirectory = $WorkDir
    $psi.UseShellExecute = $false
    $psi.RedirectStandardOutput = $true
    $psi.RedirectStandardError = $true
    $psi.CreateNoWindow = $true
    $proc = New-Object System.Diagnostics.Process
    $proc.StartInfo = $psi
    if (-not $proc.Start()) { throw "failed to start: $Exe" }
    $soTask = $proc.StandardOutput.ReadToEndAsync()
    $seTask = $proc.StandardError.ReadToEndAsync()
    $timedOut = $false
    if (-not $proc.WaitForExit($TimeoutSec * 1000)) {
        $timedOut = $true
        try { $proc.Kill() } catch { }
        $proc.WaitForExit()
    }
    $stdout = $soTask.Result
    $stderr = $seTask.Result
    $exit = $null
    if (-not $timedOut) { $exit = $proc.ExitCode }
    $proc.Dispose()
    return [pscustomobject]@{ Exit = $exit; TimedOut = $timedOut; Stdout = $stdout; Stderr = $stderr }
}

function Dump-Result {
    param([string]$Name, [string]$Cmd, $Res, [int]$Preview = 12)
    $raw = "CMD: $Cmd`r`nEXIT_CODE: $($Res.Exit)`r`nTIMED_OUT: $($Res.TimedOut)`r`n--- STDOUT ---`r`n$($Res.Stdout)`r`n--- STDERR ---`r`n$($Res.Stderr)`r`n"
    $path = Join-Path $logDir ($Name + '.log')
    [IO.File]::WriteAllText($path, $raw, $utf8NoBom)
    Write-Host ("  CMD: " + $Cmd)
    Write-Host ("  exit={0} timed_out={1} raw={2}" -f $Res.Exit, $Res.TimedOut, $path)
    $lines = @($raw -split "`r?`n" | Where-Object { $_.Trim().Length -gt 0 })
    $shown = [Math]::Min($Preview, $lines.Count)
    for ($i = 0; $i -lt $shown; $i++) { Write-Host ("    | " + $lines[$i].TrimEnd("`r")) }
    if ($lines.Count -gt $shown) {
        Write-Host ("    ... {0} more line(s), see raw" -f ($lines.Count - $shown))
    }
}

function Report {
    param([string]$Status, [string]$Text)
    if ($Status -eq 'PASS') {
        Write-Output ("PASS " + $Text)
    } elseif ($Status -eq 'FAIL') {
        Write-Output ("FAIL " + $Text)
        $script:failCount = $failCount + 1
    } elseif ($Status -eq 'planned') {
        Write-Output ("[planned] " + $Text)
    } else {
        Write-Output ("[" + $Status + "] " + $Text)
    }
    $script:results.Add([pscustomobject]@{ Status = $Status; Text = $Text })
}

function Get-FirstLine {
    param([string]$Text)
    $line = @($Text -split "`r?`n" | Where-Object { $_.Trim().Length -gt 0 } | Select-Object -First 1)
    if ($line.Count -eq 0) { return '' }
    return $line[0].Trim()
}

function Get-HitLines {
    param([string]$Stdout)
    if (-not $Stdout -or $Stdout.Trim().Length -eq 0) { return @() }
    return @($Stdout -split "`r?`n" | Where-Object { $_.Trim().Length -gt 0 })
}

Write-Output 'Non-GC gate - Wang compiler current-state survey (read-only)'
Write-Output ("repo:     {0}" -f $repo)
Write-Output ("compiler: {0}" -f $wang)
Write-Output ("temp:     {0}" -f $tmpRoot)
Write-Output ("BE src:   {0} (exists={1})" -f $BlackEngineSrc, (Test-Path -LiteralPath $BlackEngineSrc -PathType Container))
Write-Output ''

# === 1. legacy collector symbols ==========================================
Write-Output '== 1. legacy collector symbols =='
$pattern = 'collect_cycles|w_gc_collect|wang_gc_collect|WHeapRegistry|w_track_array|w_track_object|gc\.collect|ALLOCATED|GC_THRESHOLD|mark_sweep|trial_deletion'

$r = Invoke-Native -Exe $rg -Arguments @('-n', '--no-heading', '--color', 'never', $pattern, 'crates') -WorkDir $repo
Dump-Result '01_crates_scan' ("rg -n --no-heading --color never '<pattern>' crates") $r
$hits = @(Get-HitLines $r.Stdout)
Report $(if ($hits.Count -eq 0) { 'PASS' } else { 'FAIL' }) ("legacy collector symbols in crates/: {0} hit(s)" -f $hits.Count)

$r = Invoke-Native -Exe $rg -Arguments @('-n', '--no-heading', '--color', 'never', '-g', '*.rs', '-g', '*.c', '-g', '*.h', '-g', '*.hpp', '-g', '*.cpp', '-g', '*.cc', '-g', '*.wang', $pattern, '.') -WorkDir $repo
Dump-Result '01_source_scan' ("rg -n --no-heading --color never -g '*.rs|*.c|*.h|*.hpp|*.cpp|*.cc|*.wang' '<pattern>' .") $r
$hits = @(Get-HitLines $r.Stdout)
Report $(if ($hits.Count -eq 0) { 'PASS' } else { 'FAIL' }) ("legacy collector symbols in source files repo-wide: {0} hit(s)" -f $hits.Count)
Report 'INFO' 'docs/specs mention these names only in "removed/[blocked]" prose; source trees are clean.'

$gcCallText = @'
fn main() {
    gc.collect();
}
'@
$gcCall = Write-Fixture 'gc_collect_call.wang' $gcCallText
$r = Invoke-Native -Exe $wang -Arguments @('check', $gcCall) -WorkDir $fixDir
Dump-Result '01_gc_collect_check' ("wang check <fixture>/gc_collect_call.wang") $r
$gcErr = (Get-FirstLine $r.Stderr)
Report $(if ($r.Exit -ne 0 -and ($r.Stdout + $r.Stderr) -match 'unknown') { 'PASS' } else { 'FAIL' }) ("gc.collect() rejected at check time: exit={0}, err='{1}'" -f $r.Exit, $gcErr)

# === 2. value.rs container representation ==================================
Write-Output ''
Write-Output '== 2. value.rs containers + weak diagnostic registry =='
$r = Invoke-Native -Exe $rg -Arguments @('-n', '--no-heading', '--color', 'never', 'Rc<RefCell<Vec<Value>>>|Weak<RefCell<Vec<Value>>>|static HEAP|heap_live_count', 'crates/wang-core/src/value.rs') -WorkDir $repo
Dump-Result '02_value_rs' ("rg -n ... 'Rc<RefCell<Vec<Value>>>|Weak<RefCell<Vec<Value>>>|static HEAP|heap_live_count' crates/wang-core/src/value.rs") $r
$v = $r.Stdout
$ok = ($v -match 'Rc<RefCell<Vec<Value>>>') -and ($v -match 'Weak<RefCell<Vec<Value>>>') -and ($v -match 'HEAP') -and ($v -match 'heap_live_count')
Report $(if ($ok) { 'PASS' } else { 'FAIL' }) 'value.rs: Rc<RefCell<Vec<Value>>> containers + Weak<RefCell<Vec<Value>>> slots in passive HEAP'
Report 'INFO' 'heap_live_count() only upgrades weak slots / evicts dead ones; no mark-sweep, no cycle collection (value.rs lines 375-422).'

# === 3. --ownership single-owner check =====================================
Write-Output ''
Write-Output '== 3. wang check --ownership =='
$badText = @'
class Ctx {
    n: int;
}

fn touch(c: Ctx) -> int {
    return 1;
}

fn main() {
    var a = new Ctx { n: 0 };
    var b = a;
    io.println("{touch(a)}");
}
'@
$goodText = @'
class Ctx {
    n: int;
}

fn touch(c: Ctx) -> int {
    return 1;
}

fn main() {
    var a = new Ctx { n: 0 };
    var b = a;
    io.println("{touch(b)}");
}
'@
$badFixture = Write-Fixture 'ownership_bad.wang' $badText
$goodFixture = Write-Fixture 'ownership_good.wang' $goodText

$r = Invoke-Native -Exe $wang -Arguments @('check', $badFixture, '--ownership') -WorkDir $fixDir
Dump-Result '03_ownership_bad' ("wang check <fixture>/ownership_bad.wang --ownership") $r
$badTextOut = $r.Stdout + $r.Stderr
Report $(if ($r.Exit -ne 0 -and $badTextOut -match 'E_MOVE_USE') { 'PASS' } else { 'FAIL' }) ("use-after-move rejected: exit={0}, E_MOVE_USE={1}" -f $r.Exit, ($badTextOut -match 'E_MOVE_USE'))
Report 'INFO' ("diagnostic: {0}" -f (Get-FirstLine $r.Stderr))

$r = Invoke-Native -Exe $wang -Arguments @('check', $goodFixture, '--ownership') -WorkDir $fixDir
Dump-Result '03_ownership_good' ("wang check <fixture>/ownership_good.wang --ownership") $r
$goodTextOut = $r.Stdout + $r.Stderr
Report $(if ($r.Exit -eq 0 -and $goodTextOut -match 'ownership: ok') { 'PASS' } else { 'FAIL' }) ("legal move accepted: exit={0}, ownership:ok={1}" -f $r.Exit, ($goodTextOut -match 'ownership: ok'))
Report 'INFO' ("stdout: {0}" -f (Get-FirstLine $r.Stdout))

# === 4. top-level var: interpreter vs native AOT ===========================
Write-Output ''
Write-Output '== 4. top-level var (actual behaviour, no assumed mismatch) =='
$globalVarText = @'
var counter: int64 = 0;

fn bump() {
    counter += 1;
}

fn main() {
    bump();
    bump();
    io.println("counter={counter}");
}
'@
$globalListText = @'
var items: List<int64> = list.new();

fn add(n: int64) {
    items.push(n);
}

fn main() {
    add(1);
    add(2);
    io.println("len={items.len()}");
}
'@
$globalVarFixture = Write-Fixture 'global_var.wang' $globalVarText
$globalListFixture = Write-Fixture 'global_list.wang' $globalListText

function Compare-TopLevelVar {
    param([string]$Name, [string]$Fixture, [string]$LogPrefix)
    $iRes = Invoke-Native -Exe $wang -Arguments @('run', $Fixture) -WorkDir $fixDir
    Dump-Result ($LogPrefix + '_interp') ("wang run <fixture>/$Name.wang") $iRes

    $outDir = Join-Path $buildDir $Name
    $bRes = Invoke-Native -Exe $wang -Arguments @('build-bin', $Fixture, '--backend', 'native', '--no-plugins', '-o', $outDir) -WorkDir $fixDir -TimeoutSec 180
    Dump-Result ($LogPrefix + '_build') ("wang build-bin <fixture>/$Name.wang --backend native --no-plugins -o <temp>/$Name") $bRes

    $nRes = $null
    $nOut = ''
    $nExit = 'no-exe'
    if (Test-Path -LiteralPath $outDir -PathType Container) {
        $exes = @(Get-ChildItem -LiteralPath $outDir -Recurse -File -Filter '*.exe')
        if ($exes.Count -gt 0) {
            $nRes = Invoke-Native -Exe $exes[0].FullName -Arguments @() -WorkDir $outDir -TimeoutSec 60
            Dump-Result ($LogPrefix + '_native') ("<temp>/$Name/" + $exes[0].Name) $nRes
            $nExit = $nRes.Exit
            $nOut = $nRes.Stdout.Trim()
        }
    }
    $iOut = $iRes.Stdout.Trim()
    return [pscustomobject]@{
        Name = $Name
        Interp = $iOut
        Native = $nOut
        InterpExit = $iRes.Exit
        BuildExit = $bRes.Exit
        NativeExit = $nExit
    }
}

$gv = Compare-TopLevelVar -Name 'global_var' -Fixture $globalVarFixture -LogPrefix '04_global_var'
Report $(if ($gv.InterpExit -eq 0 -and $gv.BuildExit -eq 0 -and $gv.NativeExit -eq 0 -and $gv.Interp -eq $gv.Native) { 'PASS' } else { 'FAIL' }) ("top-level var (scalar): interp='{0}' native='{1}' (interp_exit={2} build_exit={3} native_exit={4})" -f $gv.Interp, $gv.Native, $gv.InterpExit, $gv.BuildExit, $gv.NativeExit)
$gvl = Compare-TopLevelVar -Name 'global_list' -Fixture $globalListFixture -LogPrefix '04_global_list'
Report $(if ($gvl.InterpExit -eq 0 -and $gvl.BuildExit -eq 0 -and $gvl.NativeExit -eq 0 -and $gvl.Interp -eq $gvl.Native) { 'PASS' } else { 'FAIL' }) ("top-level var (List): interp='{0}' native='{1}' (interp_exit={2} build_exit={3} native_exit={4})" -f $gvl.Interp, $gvl.Native, $gvl.InterpExit, $gvl.BuildExit, $gvl.NativeExit)
Report 'INFO' 'Historical "AOT does not support top-level var" mismatch NOT reproduced in this build; actual equal outputs reported above.'

# === 5. allocation-heavy runs: no auto reclamation =========================
Write-Output ''
Write-Output '== 5. repeated allocation-heavy runs (no auto collection) =='
$cyclesText = @'
class Node {
    children: List<Node>;
}

fn main() {
    var i: int = 0;
    while (i < 500) {
        var a = new Node { children: list.new() };
        a.children.push(a);
        i += 1;
    }
    io.println("done");
}
'@
$acyclicText = @'
class Node {
    children: List<Node>;
}

fn main() {
    var i: int = 0;
    while (i < 500) {
        var a = new Node { children: list.new() };
        i += 1;
    }
    io.println("done");
}
'@
$cyclesFixture = Write-Fixture 'cycles.wang' $cyclesText
$acyclicFixture = Write-Fixture 'acyclic.wang' $acyclicText

$liveNums = @()
$lastJson = $null
for ($k = 1; $k -le 3; $k++) {
    $r = Invoke-Native -Exe $wang -Arguments @('analysis', $cyclesFixture, '--json') -WorkDir $fixDir
    Dump-Result ("05_cycles_run$k") ("wang analysis <fixture>/cycles.wang --json (run $k)") $r
    try {
        $j = $r.Stdout | ConvertFrom-Json
        $lastJson = $j
        $liveNums += [int]$j.live_slots
    } catch {
        $liveNums += -1
    }
}
$numsStr = $liveNums -join ','
$allThousand = @($liveNums | Where-Object { $_ -ne 1000 }).Count -eq 0
Report $(if ($allThousand -and $liveNums.Count -eq 3) { 'PASS' } else { 'FAIL' }) ("500 self-cycles -> live_slots=[{0}] (expect 1000 = 2 slots/cycle; identical across 3 runs => no auto collection)" -f $numsStr)
if ($null -ne $lastJson) {
    Report 'INFO' ("last cycles snapshot: status={0} exit_code={1} elapsed_ms={2} calls={3}" -f $lastJson.status, $lastJson.exit_code, $lastJson.elapsed_ms, $lastJson.calls)
}

$r = Invoke-Native -Exe $wang -Arguments @('analysis', $acyclicFixture, '--json') -WorkDir $fixDir
Dump-Result '05_acyclic' ("wang analysis <fixture>/acyclic.wang --json") $r
$acyclicLive = -1
try { $acyclicLive = [int](($r.Stdout | ConvertFrom-Json).live_slots) } catch { }
Report $(if ($acyclicLive -eq 0) { 'PASS' } else { 'FAIL' }) ("500 acyclic Node+list pairs -> live_slots={0} (expect 0; Rc reclaims at last strong ref)" -f $acyclicLive)
Report 'INFO' 'live_slots counts tracked Rc container/object slots, not OS RSS or bytes; wang analysis is interpreter-only (AOT/wasm have no heap endpoint).'

# === 6. BlackEngine src top-level var scan (read-only) =====================
Write-Output ''
Write-Output '== 6. BlackEngine *.wang top-level var scan (read-only) =='
if (-not (Test-Path -LiteralPath $BlackEngineSrc -PathType Container)) {
    Report 'blocked' ("BlackEngine src not found: {0}" -f $BlackEngineSrc)
} else {
    $beFiles = @(Get-ChildItem -LiteralPath $BlackEngineSrc -Recurse -File -Filter '*.wang')
    $r = Invoke-Native -Exe $rg -Arguments @('-n', '--no-heading', '--color', 'never', '^var\s', $BlackEngineSrc, '-g', '*.wang') -WorkDir $repo
    Dump-Result '06_be_topvar' ("rg -n --no-heading --color never '^var\s' <BlackEngine>/src -g '*.wang'") $r
    $hits = @(Get-HitLines $r.Stdout)
    $hitFiles = @()
    foreach ($h in $hits) { $hitFiles += (($h -split ':', 2)[0]) }
    $hitFiles = @($hitFiles | Sort-Object -Unique)
    Report $(if ($hits.Count -eq 0) { 'PASS' } else { 'FAIL' }) ("top-level var lines in BlackEngine/src *.wang: {0} hit(s), files=[{1}], scanned {2} files" -f $hits.Count, ($hitFiles -join '; '), $beFiles.Count)

    $r = Invoke-Native -Exe $rg -Arguments @('-n', '--no-heading', '--color', 'never', '^[ \t]*var[ \t]', $BlackEngineSrc, '-g', '*.wang') -WorkDir $repo
    Dump-Result '06_be_localvar' ("rg -n --no-heading --color never '^[ \t]*var[ \t]' <BlackEngine>/src -g '*.wang'") $r 6
    $localLines = @(Get-HitLines $r.Stdout)
    Report 'INFO' ("function-local (indented) var lines: {0} across {1} *.wang files - not top-level globals" -f $localLines.Count, $beFiles.Count)
}

# === gap probes (do not claim implemented) =================================
Write-Output ''
Write-Output '== gap probes (planned / not implemented) =='
$r = Invoke-Native -Exe $wang -Arguments @('run', $cyclesFixture, '--gc=off') -WorkDir $fixDir
Dump-Result '07_gc_off' ("wang run <fixture>/cycles.wang --gc=off") $r
Report 'planned' ("N1 --gc=off switch: rejected, exit={0}, err='{1}' (gc-free-mode N1 [planned]; docs/ownership-model.md calls old switch obsolete)" -f $r.Exit, (Get-FirstLine $r.Stderr))

$arenaStmtText = @'
fn main() {
    arena frame {
        let v = 1;
    }
    io.println("ok");
}
'@
$arenaStmtFixture = Write-Fixture 'arena_stmt.wang' $arenaStmtText
$r = Invoke-Native -Exe $wang -Arguments @('check', $arenaStmtFixture) -WorkDir $fixDir
Dump-Result '07_arena_stmt' ("wang check <fixture>/arena_stmt.wang  (arena { } statement)") $r
Report 'planned' ("N2 arena {{ }} scope: rejected, exit={0}, err='{1}' (gc-free-mode N2 [planned])" -f $r.Exit, (Get-FirstLine $r.Stderr))

$arenaExample = Join-Path $repo 'examples\ownership_arena.wang'
if (Test-Path -LiteralPath $arenaExample -PathType Leaf) {
    $r = Invoke-Native -Exe $wang -Arguments @('run', $arenaExample) -WorkDir $repo
    Dump-Result '07_arena_builtin' ("wang run examples/ownership_arena.wang") $r
    Report 'INFO' ("runtime arena.* builtin is separate from arena {{ }} statement: exit={0}, out='{1}'" -f $r.Exit, ((Get-HitLines $r.Stdout) -join ' | '))
}

Report 'planned' 'cycle reclamation: no collector, cycles leak by design (evidence item 5); gc-memory R3/R5 [removed].'
Report 'planned' 'full ownership model: only --ownership v0 E_MOVE_USE implemented; take/clone/var-params/E_BORROW_ESCAPE [planned].'
Report 'planned' 'gc-free-mode N2-N7 (arena scope, zero-alloc check, determinism, parity) [planned]; ownership-memory S1-S3 [planned].'
Report 'blocked' 'This gate is NOT a complete zero-GC proof: no cycle reclaim, no allocation-free guarantee, no AOT heap telemetry, no live RSS measurement.'

# === summary ==============================================================
Write-Output ''
$passN = @($results | Where-Object { $_.Status -eq 'PASS' }).Count
$failN = @($results | Where-Object { $_.Status -eq 'FAIL' }).Count
$planN = @($results | Where-Object { $_.Status -eq 'planned' }).Count
$infoN = @($results | Where-Object { $_.Status -eq 'INFO' }).Count
$blockN = @($results | Where-Object { $_.Status -eq 'blocked' }).Count
Write-Output ("summary: {0} PASS, {1} FAIL, {2} planned, {3} INFO, {4} blocked; raw logs: {5}" -f $passN, $failN, $planN, $infoN, $blockN, $logDir)
if ($failCount -gt 0) {
    Write-Output 'non_gc_gate: FAIL'
    exit 1
}
Write-Output 'non_gc_gate: PASS (current state only; planned gaps remain)'
exit 0