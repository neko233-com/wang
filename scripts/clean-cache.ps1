# Removes reproducible Wang build caches without touching sources or commits.
# Usage:
#   pwsh scripts/clean-cache.ps1                 # prune incremental + stale build dirs
#   pwsh scripts/clean-cache.ps1 -All            # remove target/, build/, build-aot/, dist/
#   pwsh scripts/clean-cache.ps1 -KeepDays 3     # stale threshold for build/ subdirectories
param(
    [switch]$All,
    [int]$KeepDays = 7
)

$ErrorActionPreference = "Stop"
$root = Split-Path -Parent $PSScriptRoot
Set-Location $root

function Get-DirSizeMB([string]$Path) {
    if (-not (Test-Path -LiteralPath $Path)) { return 0 }
    $sum = (Get-ChildItem -LiteralPath $Path -Recurse -File -ErrorAction SilentlyContinue |
        Measure-Object Length -Sum).Sum
    if ($null -eq $sum) { return 0 }
    return [math]::Round($sum / 1MB, 2)
}

function Remove-Cache([string]$Path) {
    if (-not (Test-Path -LiteralPath $Path)) { return }
    $before = Get-DirSizeMB $Path
    Remove-Item -LiteralPath $Path -Recurse -Force
    Write-Host ("removed {0} ({1:N2} MB)" -f $Path, $before)
}

if ($All) {
    foreach ($path in @("target", "build", "build-aot", "dist", "dist-wasm")) {
        Remove-Cache (Join-Path $root $path)
    }
    foreach ($pattern in @("dist-wasm-*", ".release-check")) {
        Get-ChildItem -LiteralPath $root -Directory -Filter $pattern -ErrorAction SilentlyContinue |
            ForEach-Object { Remove-Cache $_.FullName }
    }
    Write-Host "cache cleaned"
    exit 0
}

# Incremental artifacts are the largest and cheapest to regenerate.
foreach ($profile in @("debug", "release")) {
    Remove-Cache (Join-Path $root "target\$profile\incremental")
}

# Stale per-target build folders from AOT/WASM experiments.
foreach ($base in @("build", "build-aot", "dist")) {
    $dir = Join-Path $root $base
    if (-not (Test-Path -LiteralPath $dir)) { continue }
    $cutoff = (Get-Date).AddDays(-$KeepDays)
    Get-ChildItem -LiteralPath $dir -Directory -ErrorAction SilentlyContinue |
        Where-Object { $_.LastWriteTime -lt $cutoff } |
        ForEach-Object { Remove-Cache $_.FullName }
}

$free = (Get-PSDrive -Name ([IO.Path]::GetPathRoot($root).TrimEnd(':', '\'))).Free
Write-Host ("cache pruned; free space {0:N2} MB" -f ($free / 1MB))
