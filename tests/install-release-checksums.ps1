# Isolated Windows installer checksum seam. Never dot-source install.ps1
# itself: its entrypoint changes PATH/current and can invoke real downloads.
[CmdletBinding()]
param([Parameter(Mandatory = $true)][string]$ScratchRoot)

$ErrorActionPreference = "Stop"
$repo = Split-Path -Parent $PSScriptRoot
$installer = Join-Path $repo 'scripts/install.ps1'
$mirror = Join-Path $repo 'site/install.ps1'
$bytes = [IO.File]::ReadAllBytes($installer)
if ($bytes.Length -lt 3 -or [BitConverter]::ToString($bytes, 0, 3) -cne 'EF-BB-BF' -or
    [Convert]::ToBase64String($bytes) -cne [Convert]::ToBase64String([IO.File]::ReadAllBytes($mirror))) {
    throw 'The standalone installer must retain its UTF-8 BOM and exact site source mirror.'
}

$tokens = $null
$errors = $null
$ast = [Management.Automation.Language.Parser]::ParseFile($installer, [ref]$tokens, [ref]$errors)
if ($errors) { throw "Installer parse failed: $($errors[0].Message)" }
function Calls($Tree, [string]$Name) {
    @($Tree.FindAll({
        param($node)
        $node -is [Management.Automation.Language.CommandAst] -and $node.GetCommandName() -ceq $Name
    }, $true))
}

$top = $ast.EndBlock.Statements
$gate = @(Calls $ast 'Get-ReleaseChecksum')
$verify = @(Calls $ast 'Verify-PackageChecksum')
$use = @($top | Where-Object {
    $_ -is [Management.Automation.Language.IfStatementAst] -and $_.Clauses[0].Item1.Extent.Text -ceq '$Use'
})
if ($gate.Count -ne 1 -or $verify.Count -ne 1 -or $use.Count -ne 1) {
    throw 'Expected one release table gate, one downloaded-package verifier, and one explicit local route.'
}
$stage = @($top | Where-Object {
    $_ -is [Management.Automation.Language.AssignmentStatementAst] -and
    $_.Left.Extent.Text -ceq '$expectedChecksum' -and @(Calls $_.Right 'Get-ReleaseChecksum').Count -eq 1
})
$earlySwitch = @(Calls $use[0] 'Switch-Current')
$earlyReturn = @($use[0].FindAll({
    param($node)
    $node -is [Management.Automation.Language.ReturnStatementAst]
}, $true))
$earlyPath = @(Calls $use[0] 'Ensure-UserPath')
if ($stage.Count -ne 1 -or $earlySwitch.Count -ne 1 -or $earlyReturn.Count -ne 1 -or $earlyPath.Count -ne 1 -or
    $use[0].Extent.EndOffset -ge $gate[0].Extent.StartOffset -or
    $earlyReturn[0].Extent.StartOffset -le $earlyPath[0].Extent.EndOffset) {
    throw 'Explicit local -Use must still return before a required top-level release gate.'
}
$switches = @(Calls $ast 'Switch-Current')
$paths = @(Calls $ast 'Ensure-UserPath')
if ($switches.Count -ne 3 -or $paths.Count -ne 3 -or
    @($switches | Where-Object { $_.Extent.StartOffset -gt $gate[0].Extent.EndOffset }).Count -ne 2 -or
    @($paths | Where-Object { $_.Extent.StartOffset -gt $gate[0].Extent.EndOffset }).Count -ne 2) {
    throw 'Both release-driven current/PATH paths must follow the checksum table gate.'
}
$extract = @(Calls $ast 'Expand-Archive') + @(Calls $ast 'Start-Process')
$packageDownload = @(Calls $ast 'Download-File' | Where-Object { $_.Extent.Text.Contains('$asset.browser_download_url') })
$targetSwitch = @($switches | Where-Object { $_.Extent.StartOffset -gt $verify[0].Extent.EndOffset })
if ($extract.Count -ne 2 -or $packageDownload.Count -ne 1 -or
    $packageDownload[0].Extent.EndOffset -ge $verify[0].Extent.StartOffset -or
    $targetSwitch.Count -ne 1 -or
    @($extract | Where-Object { $_.Extent.StartOffset -le $verify[0].Extent.EndOffset }).Count -ne 0) {
    throw 'The downloaded-package digest must be checked before extraction and the fresh install switch.'
}
"PASS source order, cached/current gate, distinct local -Use and source mirror"

$helpers = @($top | Where-Object {
    $_ -is [Management.Automation.Language.FunctionDefinitionAst] -and
    $_.Name -in @('Get-ReleaseChecksum', 'Verify-PackageChecksum')
})
if ($helpers.Count -ne 2) { throw 'Expected two actual installer checksum helpers.' }
# Load only these exact functions; do not execute any installer entrypoint.
. ([scriptblock]::Create(($helpers.Extent.Text -join [Environment]::NewLine)))

$root = Get-Item -LiteralPath $ScratchRoot -Force
if (-not $root.PSIsContainer -or ($root.Attributes -band [IO.FileAttributes]::ReparsePoint)) {
    throw 'Provide an existing private scratch directory, not a link.'
}
$work = Join-Path $root.FullName ("wang-checksum-seam-" + [guid]::NewGuid().ToString("N"))
[void][IO.Directory]::CreateDirectory($work)
$sumFile = Join-Path $work 'SHA256SUMS'
$package = Join-Path $work 'fixture-package.bin'
$script:uri = 'fixture:release/SHA256SUMS'
$script:downloadCount = 0
$script:fakeMode = ''
$script:checksumText = ''
$utf8 = [Text.UTF8Encoding]::new($false)

function Download-File([string]$Url, [string]$OutFile) {
    if ($Url -cne $script:uri -or $OutFile -cne $sumFile) { throw 'Unexpected fake download.' }
    $script:downloadCount++
    if ($script:fakeMode -ceq 'download') {
        [IO.File]::WriteAllText($OutFile, 'incomplete local fixture', $utf8)
        throw 'synthetic local download failure'
    }
    [IO.File]::WriteAllText($OutFile, $script:checksumText, $utf8)
    return $Url
}
function Get-Content {
    [CmdletBinding()]
    param([Parameter(Mandatory = $true)][string]$LiteralPath)
    if ($LiteralPath -cne $sumFile) { throw 'Unexpected checksum read.' }
    if ($script:fakeMode -ceq 'read') { throw 'synthetic local read failure' }
    Microsoft.PowerShell.Management\Get-Content -LiteralPath $LiteralPath -ErrorAction Stop
}
function Refuses([string]$Name, [string]$Message, [scriptblock]$Attempt) {
    $failure = $null
    try { & $Attempt | Out-Null } catch { $failure = $_.Exception.Message }
    if (-not $failure -or -not $failure.Contains($Message)) { throw "$Name gave the wrong result: $failure" }
    if ([IO.File]::Exists($sumFile)) { throw "$Name left its temporary checksum file" }
    "PASS $Name"
}

$assetName = 'wang-1.0.0-x86_64-pc-windows-msvc.msi'
$present = @{ assets = @(@{ name = 'SHA256SUMS'; browser_download_url = $script:uri }) }
$absent = @{ assets = @(@{ name = $assetName }) }
$empty = @{ assets = @(@{ name = 'SHA256SUMS'; browser_download_url = '' }) }
try {
    [IO.File]::WriteAllText($package, 'ordinary data, not an executable or an installer', $utf8)
    $hash = (Get-FileHash -LiteralPath $package -Algorithm SHA256).Hash.ToLowerInvariant()
    $other = if ($hash -ceq ('0' * 64)) { '1' * 64 } else { '0' * 64 }

    Refuses 'missing entire table' '缺少可下载的 SHA256SUMS' { Get-ReleaseChecksum $assetName $absent $sumFile }
    Refuses 'missing table URL' '缺少可下载的 SHA256SUMS' { Get-ReleaseChecksum $assetName $empty $sumFile }
    if ($script:downloadCount -ne 0) { throw 'Missing manifest or URL should not invoke the downloader' }

    $script:fakeMode = 'download'
    Refuses 'unavailable table download' '无法下载所选 Release 的 SHA256SUMS' {
        Get-ReleaseChecksum $assetName $present $sumFile
    }
    $script:fakeMode = 'read'
    Refuses 'unavailable table read' '无法读取所选 Release 的 SHA256SUMS' {
        Get-ReleaseChecksum $assetName $present $sumFile
    }
    $script:fakeMode = ''
    $script:checksumText = "$hash  different-file.msi"
    Refuses 'no selected entry' "SHA256SUMS 中没有 $assetName" { Get-ReleaseChecksum $assetName $present $sumFile }
    $script:checksumText = "not-hex  $assetName"
    Refuses 'invalid selected digest' '摘要格式无效' { Get-ReleaseChecksum $assetName $present $sumFile }
    $script:checksumText = "$hash  $assetName" + [Environment]::NewLine + "$other  $assetName"
    Refuses 'conflicting duplicate hashes' '摘要冲突' { Get-ReleaseChecksum $assetName $present $sumFile }

    $script:checksumText = "$($hash.ToUpperInvariant())  $assetName" + [Environment]::NewLine + "$hash  $assetName"
    $expected = Get-ReleaseChecksum $assetName $present $sumFile
    if ($expected -cne $hash -or [IO.File]::Exists($sumFile)) { throw 'Same digest duplicates must stay valid with cleanup.' }
    Verify-PackageChecksum $package $expected
    "PASS valid table and real matching bytes"

    Refuses 'wrong package bytes' 'SHA256 校验失败' { Verify-PackageChecksum $package $other }
} finally {
    # Only fixed files under the new private directory; never recursive.
    [IO.File]::Delete($package)
    [IO.File]::Delete($sumFile)
    [IO.Directory]::Delete($work, $false)
}
