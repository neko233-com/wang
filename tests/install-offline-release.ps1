# Read-only seams, except for explicit inert files under the caller's private
# scratch. Never dot-source the installer or invoke msiexec, WiX or any payload.
[CmdletBinding()]
param([Parameter(Mandatory)][string]$ScratchRoot)

$ErrorActionPreference = 'Stop'
$repo = Split-Path -Parent $PSScriptRoot
$src = Join-Path $repo 'scripts/install.ps1'
$mirror = Join-Path $repo 'site/install.ps1'
if ([Convert]::ToBase64String([IO.File]::ReadAllBytes($src)) -cne
    [Convert]::ToBase64String([IO.File]::ReadAllBytes($mirror))) {
    throw 'Offline source must also be the exact tracked site mirror.'
}
$tokens = $null; $errors = $null
$ast = [Management.Automation.Language.Parser]::ParseFile($src, [ref]$tokens, [ref]$errors)
if ($errors) { throw $errors[0].Message }
function Calls($Node, [string]$Name) {
    @($Node.FindAll({
        param($n)
        $n -is [Management.Automation.Language.CommandAst] -and $n.GetCommandName() -ceq $Name
    }, $true))
}
$top = $ast.EndBlock.Statements
$release = @($top | Where-Object { $_ -is [Management.Automation.Language.IfStatementAst] -and
    @(Calls $_ 'Resolve-OfflineRelease').Count -eq 1 })
$copy = @(Calls $ast 'Copy-OfflineReleaseFile' | Where-Object { $_.Extent.Text.Contains('$asset.local_file') })
$verify = @(Calls $ast 'Verify-PackageChecksum')
$msi = @(Calls $ast 'Start-Process')
$publish = @(Calls $ast 'Publish-OfflinePayload')
$current = @(@(Calls $ast 'Switch-Current') + @(Calls $ast 'Ensure-UserPath') |
    Sort-Object { $_.Extent.StartOffset })
$n = @($current | Where-Object { $_.Extent.StartOffset -gt $publish[0].Extent.EndOffset })
if ($release.Count -ne 1 -or $copy.Count -ne 1 -or $verify.Count -ne 1 -or
    $msi.Count -ne 1 -or $publish.Count -ne 1 -or $n.Count -ne 2 -or
    $release[0].Clauses[0].Item1.Extent.Text -cne '$offline' -or
    @(Calls $release[0].Clauses[0].Item2 'Resolve-Release').Count -ne 0 -or
    @(Calls $release[0].ElseClause 'Resolve-Release').Count -ne 1 -or
    $copy[0].Extent.EndOffset -ge $verify[0].Extent.StartOffset -or
    $verify[0].Extent.EndOffset -ge $msi[0].Extent.StartOffset -or
    $msi[0].Extent.EndOffset -ge $publish[0].Extent.StartOffset) {
    throw 'Local copy and digest must precede extraction, publication and activation; online resolution is separate.'
}
$onlineOnly = @($top | Where-Object { $_ -is [Management.Automation.Language.IfStatementAst] -and
    $_.Clauses[0].Item1.Extent.Text -ceq '-not $offline' -and $_.Extent.Text.Contains('$env:GITHUB_TOKEN') })
if ($onlineOnly.Count -ne 1) { throw 'Offline dispatch must not read GitHub credentials.' }
$stage = @($top | Where-Object { $_ -is [Management.Automation.Language.AssignmentStatementAst] -and
    $_.Left.Extent.Text -ceq '$expectedChecksum' -and @(Calls $_ 'Get-ReleaseChecksum').Count -eq 1 })
if ($stage.Count -ne 1 -or $stage[0].Extent.EndOffset -ge $copy[0].Extent.StartOffset) {
    throw 'Expected the actual release checksum before staging the selected package.'
}
'PASS tracked mirror and offline resolve/copy/verify/extract/publish/activate order'

$names = @('Get-OfflineEntry','Resolve-OfflineRelease','Copy-OfflineReleaseFile','Get-OfflineChecksumEntry',
    'Get-ReleaseChecksum','Verify-PackageChecksum','Publish-OfflinePayload')
$defs = @($top | Where-Object { $_ -is [Management.Automation.Language.FunctionDefinitionAst] -and $_.Name -cin $names })
if ($defs.Count -ne $names.Count) { throw 'Expected exact production helper definitions only.' }
. ([scriptblock]::Create(($defs.Extent.Text -join [Environment]::NewLine)))
function Download-File { throw 'Network downloader must not be reached.' }
function Start-Process { throw 'No installer process is allowed.' }
function Switch-Current { throw 'No junction changes are allowed.' }
function Ensure-UserPath { throw 'No PATH changes are allowed.' }

$root = Get-Item -LiteralPath $ScratchRoot -Force
if (!$root.PSIsContainer -or ($root.Attributes -band [IO.FileAttributes]::ReparsePoint)) { throw 'Expected physical private scratch.' }
$work = Join-Path $root.FullName ('offline-seam-' + [guid]::NewGuid().ToString('N'))
$files = [Collections.Generic.List[string]]::new()
$dirs = [Collections.Generic.List[string]]::new()
function OwnDir([string]$Path) {
    [void][IO.Directory]::CreateDirectory($Path)
    $dirs.Add($Path)
    return $Path
}
function OwnText([string]$Path, [string]$Text) {
    if (!$files.Contains($Path)) { $files.Add($Path) }
    [IO.File]::WriteAllText($Path, $Text, [Text.UTF8Encoding]::new($false))
}
function Refuses([string]$Label,[string]$Expected,[scriptblock]$Act) {
    $got = ''
    try { & $Act | Out-Null } catch { $got = $_.Exception.Message }
    if (!$got.Contains($Expected)) { throw "$Label gave an unexpected result: $got" }
    "PASS $Label"
}
function Sha([string]$Path) {(Get-FileHash -LiteralPath $Path -Algorithm SHA256).Hash.ToLowerInvariant()}
try {
    $releaseRoot = OwnDir $work
    $v1 = OwnDir (Join-Path $releaseRoot 'v1.2.3')
    $v2 = OwnDir (Join-Path $releaseRoot 'v1.2.4')
    $target = 'x86_64-pc-windows-msvc'
    $name1 = "wang-1.2.3-$target.msi"
    $name2 = "wang-1.2.4-$target.msi"
    $file1 = Join-Path $v1 $name1
    $file2 = Join-Path $v2 $name2
    $table1 = Join-Path $v1 'SHA256SUMS'
    $table2 = Join-Path $v2 'SHA256SUMS'
    $tempSum = Join-Path $work 'staged.checksums'
    $staged = Join-Path $work 'staged.inert'
    $files.Add($tempSum);$files.Add($staged)
    OwnText $file1 'ordinary inert fixture for the first version'
    OwnText $file2 'distinct ordinary inert fixture for the second version'
    $h1 = Sha $file1; $h2 = Sha $file2
    OwnText $table1 ("$h1  $name1" + [Environment]::NewLine + "$h2  documentation.txt")
    OwnText $table2 "$h2  $name2"

    $a = Resolve-OfflineRelease $releaseRoot 'v1.2.3' $target
    $b = Resolve-OfflineRelease $releaseRoot '1.2.4' $target
    if ($a.tag_name -cne 'v1.2.3' -or $b.tag_name -cne 'v1.2.4' -or $h1 -ceq $h2 -or
        $a.assets[1].local_file -cne $file1 -or $b.assets[1].local_file -cne $file2 -or
        (Get-ReleaseChecksum $name1 $a $tempSum) -cne $h1 -or
        (Get-ReleaseChecksum $name2 $b $tempSum) -cne $h2 -or [IO.File]::Exists($tempSum)) {
        throw 'Two explicitly selected versions must have independent verified inputs and no leftover table.'
    }
    Copy-OfflineReleaseFile $b.assets[1].local_file $staged 1GB
    Verify-PackageChecksum $staged $h2
    'PASS two exact versions, whole local tables and staged selected bytes'

    Refuses 'no latest' '精确的 -Version' { Resolve-OfflineRelease $releaseRoot 'latest' $target }
    Refuses 'no implicit nonlocal source' '本机固定磁盘上的绝对目录' { Resolve-OfflineRelease 'relative' '1.2.3' $target }
    Refuses 'no native architecture fallback' '离线包' { Resolve-OfflineRelease $releaseRoot '1.2.3' 'aarch64-pc-windows-msvc' }
    [IO.File]::Delete($table2)
    Refuses 'require the whole table even with payload present' '离线 SHA256SUMS' {
        Resolve-OfflineRelease $releaseRoot '1.2.4' $target
    }
    OwnText $table2 "$h2  different.msi"
    Refuses 'require the exact selected digest' '没有 wang-1.2.4' { Get-ReleaseChecksum $name2 $b $tempSum }
    OwnText $table2 ("$h2  $name2" + [Environment]::NewLine + 'invalid  unrelated.txt')
    Refuses 'reject malformed unselected row' '格式无效' { Get-ReleaseChecksum $name2 $b $tempSum }
    OwnText $table2 ("$h2  $name2" + [Environment]::NewLine + "$h1  $name2")
    Refuses 'reject conflicting hashes for selected asset' '摘要冲突' { Get-ReleaseChecksum $name2 $b $tempSum }
    if ([IO.File]::Exists($tempSum)) { throw 'A rejected table left its temporary copy.' }
    Refuses 'staged digest mismatch before extraction' 'SHA256 校验失败' { Verify-PackageChecksum $staged $h1 }
    Refuses 'no overwrite in private input staging' 'staged.inert' {
        Copy-OfflineReleaseFile $a.assets[1].local_file $staged 1GB
    }
    if ((Sha $staged) -cne $h2) { throw 'The first staged copy changed.' }

    # Exercise only publication of inert fixture file names; no installer or DLL is opened.
    $extract = OwnDir (Join-Path $work 'extract')
    $folders = OwnDir (Join-Path $extract 'Languages')
    $payload = OwnDir (Join-Path $folders 'wang')
    $exe = Join-Path $payload 'wang.exe'
    $dll = Join-Path $payload 'wang_host.dll'
    OwnText $exe 'ordinary inert app-label data'
    $versions = Join-Path $work 'versions'
    $dest = Join-Path $versions 'v1.2.3'
    $anchor = Join-Path $work 'current-untouched.txt'
    OwnText $anchor 'original selection sentinel'
    $before = Sha $anchor
    Refuses 'missing extracted host prevents publication' '离线解包 wang_host.dll' {
        Publish-OfflinePayload $extract $versions $dest
    }
    if ([IO.Directory]::Exists($versions)) { throw 'Missing payload should not create a managed directory.' }
    OwnText $dll 'ordinary inert host-label data'
    $dirs.Add($versions);$dirs.Add($dest)
    $destExe = Join-Path $dest 'wang.exe'
    $destDll = Join-Path $dest 'wang_host.dll'
    $files.Add($destExe);$files.Add($destDll)
    Publish-OfflinePayload $extract $versions $dest
    if ((Sha $destExe) -cne (Sha $exe) -or (Sha $destDll) -cne (Sha $dll) -or (Sha $anchor) -cne $before) {
        throw 'Staged pair publication must not alter the old selection sentinel.'
    }
    'PASS both extracted files copied together in private workspace without activation'
    Refuses 'previous version is never overwritten' '不会覆盖' { Publish-OfflinePayload $extract $versions $dest }
    if ((Sha $destExe) -cne (Sha $exe) -or (Sha $anchor) -cne $before) { throw 'Existing files changed.' }
} finally {
    foreach ($file in $files) { [IO.File]::Delete($file) }
    for ($i = $dirs.Count - 1; $i -ge 0; $i--) {
        if ([IO.Directory]::Exists($dirs[$i])) { [IO.Directory]::Delete($dirs[$i], $false) }
    }
}
