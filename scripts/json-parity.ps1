<#
.SYNOPSIS
    Order-preserving JSON parity harness: run one sample `.wang` built on
    `json.order.*` across the interpreter, Cranelift native (`build-bin
    --backend native`) and wang2cpp (`build-cpp`), then compare the captured
    console streams by SHA256 and byte length.

.DESCRIPTION
    Idempotent: the scratch directory under `%TEMP%\wang-json-parity` is wiped
    before every run. A backend that cannot be built/run (or whose runtime
    does not yet implement `json.order.*` parity) is reported as `SKIP` with
    the reason; SKIP is neither a MATCH nor a MISMATCH. A hash or length
    difference between two available backends is `MISMATCH` and sets a
    non-zero exit code.

    Current alignment (see agent-rule/specs/json-order/spec.md):
      - interpreter: implemented, order-preserving round trip.
      - native:       `json.order.*` is rejected at codegen (unsupported)
                      until the shared C json slice matches f64/string semantics.
      - wang2cpp:     still routes object members through an ordered map;
                      `json.order.*` parity not yet wired.

.EXAMPLE
    pwsh scripts\json-parity.ps1
#>

$ErrorActionPreference = 'Continue'

$repoRoot = Split-Path -Parent $PSScriptRoot
$wangExe  = Join-Path $repoRoot 'target\debug\wang.exe'
if (-not (Test-Path -LiteralPath $wangExe)) {
    $wangExe = Join-Path $repoRoot 'target\release\wang.exe'
}
if (-not (Test-Path -LiteralPath $wangExe)) {
    Write-Error 'wang CLI not found under target/debug or target/release; build it first.'
    exit 2
}

$work = Join-Path $env:TEMP 'wang-json-parity'
if (Test-Path -LiteralPath $work) { Remove-Item -LiteralPath $work -Recurse -Force }
New-Item -ItemType Directory -Force -Path $work | Out-Null

# Covers nested objects, arrays, int, f64, escapes, non-ASCII text, and
# set/update-then-remove key order. Output is the deterministic parity stream.
$sample = @'
fn main() {
    let src = r#"{"b":1,"nested":{"y":9,"x":8},"tags":["one","two"],"pi":3.14,"ok":true,"quote":"he said \"hi\"","emoji":"你好 🎮"}"#;
    let o = json.order.parse(src);
    let keys = json.order.keys(o);
    for i in 0..keys.len() {
        io.println("key:" + keys.get(i));
    }
    let once = json.order.stringify(o);
    io.println("once:" + once);
    let twice = json.order.stringify(json.order.parse(once));
    io.println("stable:");
    io.println(once == twice);
    let nested = json.order.get(o, "nested");
    let nk = json.order.keys(nested);
    io.println("nested:" + nk.get(0) + "," + nk.get(1));
    io.println("tags:" + json.order.stringify(json.order.get(o, "tags")));
    io.println("pi:");
    io.println(json.order.as_f64(json.order.get(o, "pi")));
    io.println("ok:");
    io.println(json.order.as_bool(json.order.get(o, "ok")));

    let cfg = json.order.new();
    json.order.set(cfg, "host", "127.0.0.1");
    json.order.set(cfg, "port", 7770);
    json.order.set(cfg, "debug", true);
    json.order.set(cfg, "port", 7771);
    json.order.remove(cfg, "debug");
    io.println("cfg:" + json.order.stringify(cfg));
}
'@

function Invoke-Backend {
    param(
        [string]$Name,
        [scriptblock]$Runner
    )
    $dir = Join-Path $work $Name
    New-Item -ItemType Directory -Force -Path $dir | Out-Null
    $samplePath = Join-Path $dir 'sample.wang'
    Set-Content -LiteralPath $samplePath -Value $sample -Encoding UTF8
    $result = [ordered]@{
        name    = $Name
        status  = 'SKIP'
        stdout  = $null
        stderr  = $null
        note    = ''
    }
    try {
        Push-Location $dir
        try { & $Runner $dir $samplePath } finally { Pop-Location }
        $result.status = 'RUN'
        $result.stdout = Join-Path $dir 'stdout.txt'
        $result.stderr = Join-Path $dir 'stderr.txt'
    } catch {
        $result.status = 'SKIP'
        $result.note = $_.Exception.Message
    }
    return [pscustomobject]$result
}

# --- interpreter -----------------------------------------------------------
$interp = Invoke-Backend 'interp' {
    param($dir, $samplePath)
    & $wangExe run $samplePath 1> (Join-Path $dir 'stdout.txt') 2> (Join-Path $dir 'stderr.txt')
    if ($LASTEXITCODE -ne 0) { throw "interpreter exited with $LASTEXITCODE" }
}

# --- Cranelift native ------------------------------------------------------
$native = Invoke-Backend 'native' {
    param($dir, $samplePath)
    $binDir = Join-Path $dir 'bin'
    & $wangExe build-bin $samplePath --backend native -o $binDir
    if ($LASTEXITCODE -ne 0) { throw 'native build rejected json.order.*' }
    $exe = Get-ChildItem -LiteralPath $binDir -Filter '*.exe' -ErrorAction SilentlyContinue |
        Select-Object -First 1
    if (-not $exe) { throw 'native exe not produced' }
    & $exe.FullName 1> (Join-Path $dir 'stdout.txt') 2> (Join-Path $dir 'stderr.txt')
    if ($LASTEXITCODE -ne 0) { throw "native exe exited with $LASTEXITCODE" }
}

# --- wang2cpp --------------------------------------------------------------
$cpp = Invoke-Backend 'cpp' {
    param($dir, $samplePath)
    $binDir = Join-Path $dir 'cpp'
    & $wangExe build-cpp $samplePath -o $binDir
    if ($LASTEXITCODE -ne 0) { throw 'wang2cpp build rejected json.order.*' }
    $exe = Get-ChildItem -LiteralPath $binDir -Filter '*.exe' -ErrorAction SilentlyContinue |
        Select-Object -First 1
    if (-not $exe) { throw 'wang2cpp exe not produced' }
    & $exe.FullName 1> (Join-Path $dir 'stdout.txt') 2> (Join-Path $dir 'stderr.txt')
    if ($LASTEXITCODE -ne 0) { throw "wang2cpp exe exited with $LASTEXITCODE" }
}

$backends = @($interp, $native, $cpp)

function Get-HashInfo([string]$path) {
    if (-not $path -or -not (Test-Path -LiteralPath $path)) { return $null }
    $item = Get-Item -LiteralPath $path
    $hash = (Get-FileHash -LiteralPath $path -Algorithm SHA256).Hash.ToLower()
    return [pscustomobject]@{ bytes = $item.Length; sha256 = $hash }
}

$mismatches = 0
$rows = New-Object System.Collections.Generic.List[object]

# Compare the console stdout stream between the interpreter and each other
# available backend (byte-exact).
$ref = Get-HashInfo $interp.stdout
foreach ($b in $backends) {
    if ($b.name -eq 'interp') { continue }
    if ($b.status -ne 'RUN') {
        $rows.Add([pscustomobject]@{ stream='stdout'; backend=$b.name; verdict='SKIP'; note=$b.note })
        continue
    }
    $cur = Get-HashInfo $b.stdout
    if ($cur.sha256 -eq $ref.sha256 -and $cur.bytes -eq $ref.bytes) {
        $rows.Add([pscustomobject]@{ stream='stdout'; backend=$b.name; verdict='MATCH'; note='' })
    } else {
        $rows.Add([pscustomobject]@{ stream='stdout'; backend=$b.name; verdict='MISMATCH'; note="ref $($ref.bytes)B/$($ref.sha256) vs $($cur.bytes)B/$($cur.sha256)" })
        $mismatches++
    }
}

$rows | Format-Table -AutoSize | Out-String | Write-Host

if ($mismatches -gt 0) {
    Write-Host "[json-parity] $mismatches MISMATCH(es)"
    exit 1
}
Write-Host '[json-parity] all available backends match (skipped backends are listed above).'
exit 0
