# Build the static site, including a fresh Wasm playground and installer copies.
# Usage: .\scripts\build-site.ps1 [-SkipWasm]
[CmdletBinding()]
param([switch]$SkipWasm)

$ErrorActionPreference = "Stop"
$root = Split-Path -Parent $PSScriptRoot
Push-Location $root
try {
    if (-not $SkipWasm) {
        Write-Host "[site] building wasm runtime" -ForegroundColor Cyan
        cargo build -p wang-wasm --target wasm32-unknown-unknown --release
        Copy-Item "target\wasm32-unknown-unknown\release\wang_wasm.wasm" "crates\wang-core\assets\wang_wasm.wasm" -Force
        cargo build -p wang-cli
    }

    $wang = Join-Path $root "target\debug\wang.exe"
    if (-not (Test-Path -LiteralPath $wang)) { throw "missing $wang; run cargo build -p wang-cli" }

    $playground = Join-Path $root "site\playground"
    if (Test-Path -LiteralPath $playground) { Remove-Item -LiteralPath $playground -Recurse -Force }
    New-Item -ItemType Directory -Force -Path $playground | Out-Null
    & $wang build "examples\tour.wang" --target wasm -o $playground
    if ($LASTEXITCODE -ne 0) { throw "wasm playground build failed" }

    Copy-Item "scripts\install.ps1" "site\install.ps1" -Force
    Copy-Item "scripts\install.sh" "site\install.sh" -Force
    Copy-Item "install.cmd" "site\install.cmd" -Force
    Copy-Item "LICENSE" "site\LICENSE" -Force

    # Add a small way back to the marketing site on the generated playground.
    $index = Join-Path $playground "index.html"
    $html = Get-Content -LiteralPath $index -Raw
    if ($html -notmatch "wang-site-back") {
        $back = @'
<style id="wang-site-back-style">
#wang-site-back{position:fixed;left:16px;top:14px;z-index:9999;font:11px/1.4 ui-monospace,monospace;color:#c8ff4d;text-decoration:none;background:rgba(8,9,11,.78);border:1px solid rgba(200,255,77,.28);padding:7px 10px;border-radius:3px;backdrop-filter:blur(8px)}
#wang-site-back:hover{background:#c8ff4d;color:#08090b}
</style>
<a id="wang-site-back" href="/">← wang.neko233.com</a>
'@
        $html = $html -replace "</body>", "$back`n</body>"
        Set-Content -LiteralPath $index -Value $html -Encoding UTF8
    }

    $size = (Get-ChildItem -LiteralPath "site" -Recurse -File | Measure-Object Length -Sum).Sum
    Write-Host ("[site] ready: {0:N1} MB in site/" -f ($size / 1MB)) -ForegroundColor Green
} finally {
    Pop-Location
}
