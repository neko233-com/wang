#requires -Version 7.0
<#
.SYNOPSIS
    Repair the "cannot select model" state in OpenCode Rune for a project.

.DESCRIPTION
    OpenCode Rune keeps model discovery in its background service. A stale
    service can return an empty model list for a newly opened directory, which
    makes the model picker unusable. Restarting the service reloads the catalog;
    this script also verifies the list is non-empty before returning success.

.PARAMETER ProjectDirectory
    Directory to verify. Defaults to the current directory.

.EXAMPLE
    pwsh -File .\scripts\fix-opencode-rune.ps1

.EXAMPLE
    pwsh -File .\scripts\fix-opencode-rune.ps1 -ProjectDirectory C:\path\to\project
#>
[CmdletBinding()]
param(
    [string]$ProjectDirectory = (Get-Location).Path
)

$ErrorActionPreference = 'Stop'

$candidates = @(
    (Join-Path $env:LOCALAPPDATA 'Programs\OpenCode Rune\opencode-cli.exe'),
    (Get-Command opencode-cli.exe -ErrorAction SilentlyContinue | Select-Object -First 1).Source,
    (Get-Command opencode -ErrorAction SilentlyContinue | Select-Object -First 1).Source
) | Where-Object { $_ -and (Test-Path -LiteralPath $_) } | Select-Object -Unique

if (-not $candidates) {
    throw 'OpenCode Rune CLI not found. Install OpenCode Rune or add opencode to PATH.'
}

$cli = @($candidates)[0]
if (-not (Test-Path -LiteralPath $ProjectDirectory)) {
    throw "Project directory does not exist: $ProjectDirectory"
}

Push-Location -LiteralPath $ProjectDirectory
try {
    Write-Host "Restarting OpenCode Rune service in $ProjectDirectory"
    & $cli service restart
    if ($LASTEXITCODE -ne 0) {
        throw "opencode service restart failed with exit code $LASTEXITCODE"
    }

    # The service needs a moment to load the model catalog.
    Start-Sleep -Seconds 2

    $models = @(& $cli models 2>$null)
    if ($LASTEXITCODE -ne 0) {
        throw "opencode models failed with exit code $LASTEXITCODE"
    }
    if ($models.Count -eq 0) {
        throw 'OpenCode Rune returned an empty model list after restart.'
    }

    Write-Host "OpenCode Rune OK: $($models.Count) models available."
} finally {
    Pop-Location
}
