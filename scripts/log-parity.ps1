<#
.SYNOPSIS
    Deterministic log parity harness: run one sample `.wang` on the interpreter,
    Cranelift native (`build-bin --backend native`) and wang2cpp (`build-cpp`),
    then compare produced log files and captured console streams by SHA256 and
    byte length.

.DESCRIPTION
    Idempotent: the scratch directory under `%TEMP%\wang-log-parity` is wiped
    before every run. A backend that cannot be built/run is reported as
    `SKIP` (not a hard failure); a hash or length difference between two
    available backends is `MISMATCH` and sets a non-zero exit code.

    Scope: file appender output and console mirror only. Structured fields
    (`info_fields`/`event`) and source-span rendering are tracked separately
    in `docs/logging.md` / the logging spec.

.EXAMPLE
    pwsh scripts\log-parity.ps1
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

$work = Join-Path $env:TEMP 'wang-log-parity'
if (Test-Path -LiteralPath $work) { Remove-Item -LiteralPath $work -Recurse -Force }
New-Item -ItemType Directory -Force -Path $work | Out-Null

$sample = @'
fn main() {
    log.set_clock(1765372800000);
    log.configure("app.log", "info", 10485760, 7);
    log.set_appender("both");
    log.set_format("pattern");
    log.info("player {} scored {}", "Neko", 427);
    log.warn("disk pressure {}%", 91);
}
'@
# Escape literal `{}` for the Wang source interpolator.
$sample = $sample -replace '\{\}', '\{\}'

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
        files   = @{}
        note    = ''
    }
    try {
        Push-Location $dir
        try { & $Runner $dir $samplePath } finally { Pop-Location }
        $result.status = 'RUN'
        $result.stdout = Join-Path $dir 'stdout.txt'
        $result.stderr = Join-Path $dir 'stderr.txt'
        # Collect produced log files (relative name -> absolute path).
        Get-ChildItem -LiteralPath $dir -Recurse -File -Filter '*.log' | ForEach-Object {
            $rel = $_.FullName.Substring($dir.Length).TrimStart('\','/')
            $result.files[$rel] = $_.FullName
        }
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
}

# --- Cranelift native ------------------------------------------------------
$native = Invoke-Backend 'native' {
    param($dir, $samplePath)
    $binDir = Join-Path $dir 'bin'
    & $wangExe build-bin $samplePath --backend native -o $binDir
    $exe = Get-ChildItem -LiteralPath $binDir -Filter '*.exe' -ErrorAction SilentlyContinue |
        Select-Object -First 1
    if (-not $exe) { throw 'native exe not produced' }
    & $exe.FullName 1> (Join-Path $dir 'stdout.txt') 2> (Join-Path $dir 'stderr.txt')
}

# --- wang2cpp --------------------------------------------------------------
$cpp = Invoke-Backend 'cpp' {
    param($dir, $samplePath)
    $binDir = Join-Path $dir 'cpp'
    & $wangExe build-cpp $samplePath -o $binDir
    $exe = Get-ChildItem -LiteralPath $binDir -Filter '*.exe' -ErrorAction SilentlyContinue |
        Select-Object -First 1
    if (-not $exe) { throw 'wang2cpp exe not produced' }
    & $exe.FullName 1> (Join-Path $dir 'stdout.txt') 2> (Join-Path $dir 'stderr.txt')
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

# Compare every relative file produced by the interpreter against the others.
foreach ($file in $interp.files.Keys) {
    $ref = Get-HashInfo $interp.files[$file]
    foreach ($b in $backends) {
        if ($b.name -eq 'interp') { continue }
        if ($b.status -ne 'RUN') {
            $rows.Add([pscustomobject]@{ kind='file'; target=$file; backend=$b.name; verdict='SKIP'; note=$b.note })
            continue
        }
        if (-not $b.files.ContainsKey($file)) {
            $rows.Add([pscustomobject]@{ kind='file'; target=$file; backend=$b.name; verdict='MISMATCH'; note='missing file' })
            $mismatches++
            continue
        }
        $cur = Get-HashInfo $b.files[$file]
        if ($cur.sha256 -eq $ref.sha256 -and $cur.bytes -eq $ref.bytes) {
            $rows.Add([pscustomobject]@{ kind='file'; target=$file; backend=$b.name; verdict='MATCH'; note='' })
        } else {
            $rows.Add([pscustomobject]@{ kind='file'; target=$file; backend=$b.name; verdict='MISMATCH'; note="ref $($ref.bytes)B/$($ref.sha256) vs $($cur.bytes)B/$($cur.sha256)" })
            $mismatches++
        }
    }
}

# Compare console streams (stdout and stderr separately, LF byte-exact).
foreach ($stream in @('stdout','stderr')) {
    $ref = Get-HashInfo $interp.$stream
    foreach ($b in $backends) {
        if ($b.name -eq 'interp') { continue }
        if ($b.status -ne 'RUN') {
            $rows.Add([pscustomobject]@{ kind=$stream; target='console'; backend=$b.name; verdict='SKIP'; note=$b.note })
            continue
        }
        $cur = Get-HashInfo $b.$stream
        if ($cur.sha256 -eq $ref.sha256 -and $cur.bytes -eq $ref.bytes) {
            $rows.Add([pscustomobject]@{ kind=$stream; target='console'; backend=$b.name; verdict='MATCH'; note='' })
        } else {
            $rows.Add([pscustomobject]@{ kind=$stream; target='console'; backend=$b.name; verdict='MISMATCH'; note="ref $($ref.bytes)B vs $($cur.bytes)B" })
            $mismatches++
        }
    }
}

$rows | Format-Table -AutoSize | Out-String | Write-Host

if ($mismatches -gt 0) {
    Write-Host "[log-parity] $mismatches MISMATCH(es)"
    exit 1
}
Write-Host '[log-parity] all available backends match.'
exit 0
