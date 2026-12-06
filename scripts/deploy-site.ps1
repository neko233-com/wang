# Build and deploy the static site with the cf CLI.
# Usage: .\scripts\deploy-site.ps1 [-SkipBuild]
[CmdletBinding()]
param([switch]$SkipBuild)

$ErrorActionPreference = "Stop"
$root = Split-Path -Parent $PSScriptRoot
Push-Location $root
try {
    if (-not $SkipBuild) {
        & "$root\scripts\build-site.ps1"
        if ($LASTEXITCODE -ne 0) { throw "site build failed" }
    }

    $stageRoot = Join-Path $root ".deploy"
    $stage = Join-Path $stageRoot "wang"
    if (Test-Path -LiteralPath $stage) { Remove-Item -LiteralPath $stage -Recurse -Force }
    New-Item -ItemType Directory -Force -Path $stage | Out-Null
    Get-ChildItem -LiteralPath "site" -Force |
        Where-Object { $_.Name -ne ".cloudflare" } |
        Copy-Item -Destination $stage -Recurse -Force
    Copy-Item "deploy\cloudflare.config.ts" (Join-Path $stageRoot "cloudflare.config.ts") -Force

    # cf resolves the Worker name from the asset directory name; keep it "wang".
    Push-Location $stageRoot
    try {
        cf deploy wang
        if ($LASTEXITCODE -ne 0) { throw "cf deploy failed" }
    } finally {
        Pop-Location
    }
} finally {
    Pop-Location
}
