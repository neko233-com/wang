# Refresh the static Release manifest used when the GitHub API is rate-limited.
# Requires an authenticated `gh` CLI; keeps the existing file on failure.
$ErrorActionPreference = "Stop"
$root = Split-Path -Parent $PSScriptRoot
Push-Location $root
try {
    $raw = gh api "repos/neko233-com/wang/releases?per_page=30" 2>$null
    if ($LASTEXITCODE -ne 0 -or -not $raw) { throw "gh api failed" }
    $releases = $raw | ConvertFrom-Json
    $out = @()
    foreach ($r in $releases) {
        if ($r.draft) { continue }
        $out += [pscustomobject]@{
            tag_name     = $r.tag_name
            draft        = $false
            prerelease   = $r.prerelease
            published_at = $r.published_at
            assets       = @($r.assets | ForEach-Object {
                [pscustomobject]@{
                    name                 = $_.name
                    size                 = $_.size
                    browser_download_url = $_.browser_download_url
                }
            })
        }
    }
    if ($out.Count -eq 0) { throw "no published releases" }
    $text = ConvertTo-Json -InputObject $out -Depth 6
    $target = Join-Path $root "site\releases.json"
    [IO.File]::WriteAllText($target, $text + "`n", [Text.UTF8Encoding]::new($false))
    Write-Host ("[site] releases.json: {0} release(s)" -f $out.Count) -ForegroundColor Green
} catch {
    Write-Warning "release manifest not refreshed: $($_.Exception.Message)"
    exit 1
} finally {
    Pop-Location
}
