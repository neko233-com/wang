# Runs the Wang vs Go interpreter benchmarks and prints a table.
# AOT rows are not included: they need MSVC/vcvars64 and are documented in
# docs/benchmarks.md.
param(
    [string]$Wang = ".\target\release\wang.exe",
    [string]$Go = "go",
    [int]$Runs = 5
)

$ErrorActionPreference = "Stop"
$root = Split-Path -Parent $PSScriptRoot
Set-Location $root

if (-not (Test-Path -LiteralPath $Wang)) {
    throw "Wang runtime not found: $Wang (build with: cargo build -p wang-cli --release)"
}

$goBin = Join-Path $root "benchmarks\go\bin"
New-Item -ItemType Directory -Force $goBin | Out-Null
foreach ($name in @("cpu", "spawn", "pingpong")) {
    & $Go build -trimpath -ldflags "-s -w" -o (Join-Path $goBin "$name.exe") (Join-Path $root "benchmarks\go\$name.go")
    if ($LASTEXITCODE -ne 0) { throw "go build failed for $name" }
}

function Get-Median([double[]]$Values) {
    $sorted = @($Values | Sort-Object)
    return $sorted[[int][math]::Floor($sorted.Count / 2)]
}

function Measure-Wang([string]$File) {
    $values = @()
    for ($i = 0; $i -lt $Runs; $i++) {
        $line = & $Wang run $File 2>&1 | Select-Object -Last 1
        if ($line -match "ms=(\d+)") { $values += [double]$matches[1] }
    }
    return Get-Median $values
}

function Measure-Go([string]$Exe) {
    $values = @()
    for ($i = 0; $i -lt $Runs; $i++) {
        $line = & $Exe 2>&1 | Select-Object -Last 1
        if ($line -match "ms=(\d+)") { $values += [double]$matches[1] }
    }
    return Get-Median $values
}

$rows = @(
    @{ Name = "cpu 10m"; WangFile = "benchmarks\wang\cpu.wang"; GoExe = "cpu.exe" },
    @{ Name = "spawn 1000"; WangFile = "benchmarks\wang\spawn.wang"; GoExe = "spawn.exe" },
    @{ Name = "pingpong 10k"; WangFile = "benchmarks\wang\pingpong.wang"; GoExe = "pingpong.exe" }
)

"{0,-16} {1,10} {2,10} {3,10}" -f "benchmark", "wang(ms)", "go(ms)", "ratio"
foreach ($row in $rows) {
    $wangMs = Measure-Wang (Join-Path $root $row.WangFile)
    $goMs = Measure-Go (Join-Path $goBin $row.GoExe)
    $ratio = if ($goMs -gt 0) { "{0:N1}x" -f ($wangMs / $goMs) } else { "n/a" }
    "{0,-16} {1,10:N1} {2,10:N1} {3,10}" -f $row.Name, $wangMs, $goMs, $ratio
}
