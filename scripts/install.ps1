# Wang installer for Windows.
# Keeps every installed version under C:\Languages\wang\versions and switches
# the "current" junction. Supports update and rollback without reinstalling.
#
# Entrypoints:
#   - install.cmd (next to this script in a release/site package): double-click
#     or run from CMD; it launches this script with -ExecutionPolicy Bypass.
#   - PowerShell one-liner that bypasses the default Restricted policy:
#       powershell -NoProfile -ExecutionPolicy Bypass -File .\install.ps1
#
# A Restricted/AllSigned policy blocks the script at load time, before any line
# below runs; that block cannot be undone from inside this script.
[CmdletBinding()]
param(
    [string]$Version = "latest",
    [ValidateSet("auto", "github", "ghfast", "ghproxy")]
    [string]$Mirror = "auto",
    [string]$Prefix = (Join-Path $env:SystemDrive "Languages\wang"),
    [switch]$List,
    [string]$Use,
    [switch]$Force,
    [string]$OfflineReleaseRoot
)

$ErrorActionPreference = "Stop"
$offline = $PSBoundParameters.ContainsKey("OfflineReleaseRoot")
if ($offline) {
    if ($List -or $Use -or $Force -or $PSBoundParameters.ContainsKey("Mirror")) {
        throw "-OfflineReleaseRoot 不能与 -List、-Use、-Force 或 -Mirror 同用。"
    }
} else {
    [Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12
}

# --- ExecutionPolicy self-check ---------------------------------------------
# If we got here, this process was allowed to load the script. Still surface the
# policy so a user whose own shell refuses can copy the one-line bypass. The
# Security module can fail to autoload under some hosts; skip the hint then.
$EffectivePolicy = ""
try { $EffectivePolicy = (Get-ExecutionPolicy -ErrorAction Stop) } catch { $EffectivePolicy = "" }
if (-not $offline -and $EffectivePolicy -in @("Restricted", "AllSigned")) {
    Write-Host ""
    Write-Host "[wang] PowerShell ExecutionPolicy is '$EffectivePolicy'." -ForegroundColor Yellow
    Write-Host "Directly running .\install.ps1 is blocked before the script starts." -ForegroundColor Yellow
    Write-Host ""
    Write-Host "Run it with a one-shot bypass instead:" -ForegroundColor Yellow
    Write-Host '  powershell -NoProfile -ExecutionPolicy Bypass -File .\install.ps1' -ForegroundColor Green
    Write-Host ""
    Write-Host "Or download and run in one line:" -ForegroundColor Yellow
    Write-Host '  powershell -NoProfile -ExecutionPolicy Bypass -Command "irm https://wang.neko233.com/install.ps1 -OutFile install.ps1; .\install.ps1"' -ForegroundColor Green
    Write-Host ""
}

if (-not $offline) {
    $Repo = "neko233-com/wang"
    $Api = "https://api.github.com/repos/$Repo/releases"
    $Headers = @{ "User-Agent" = "wang-installer"; "Accept" = "application/vnd.github+json" }
    if ($env:GITHUB_TOKEN) {
        $Headers["Authorization"] = "Bearer $($env:GITHUB_TOKEN)"
    }
}
$VersionsDir = Join-Path $Prefix "versions"
$CurrentLink = Join-Path $Prefix "current"
$BinDir = Join-Path $env:LOCALAPPDATA "Microsoft\WindowsApps"

function Normalize-Version([string]$Value) {
    if ([string]::IsNullOrWhiteSpace($Value)) { return "" }
    return $Value.Trim().TrimStart("v", "V")
}

function Get-InstalledVersions {
    if (-not (Test-Path -LiteralPath $VersionsDir)) { return @() }
    Get-ChildItem -LiteralPath $VersionsDir -Directory |
        Sort-Object Name -Descending |
        ForEach-Object { $_.Name.TrimStart("v", "V") }
}

function Get-CurrentVersion {
    if (-not (Test-Path -LiteralPath $CurrentLink)) { return $null }
    $item = Get-Item -LiteralPath $CurrentLink -Force
    if ($item.Target) {
        return (Split-Path -Leaf ([string]$item.Target)).TrimStart("v", "V")
    }
    return $null
}

function Switch-Current([string]$Ver) {
    $dir = Join-Path $VersionsDir ("v" + $Ver)
    $exe = Join-Path $dir "wang.exe"
    if (-not (Test-Path -LiteralPath $exe)) {
        throw "版本 v$Ver 未安装：$dir"
    }
    if (Test-Path -LiteralPath $CurrentLink) {
        # cmd rmdir only removes the junction; Remove-Item -Recurse may follow it.
        cmd /c rmdir "$CurrentLink" | Out-Null
    }
    New-Item -ItemType Junction -Path $CurrentLink -Target $dir | Out-Null
    Write-Host "[wang] current -> v$Ver" -ForegroundColor Green
}

function Ensure-UserPath {
    $path = [Environment]::GetEnvironmentVariable("Path", "User")
    if ($null -eq $path) { $path = "" }
    $entries = $path.Split(";") | Where-Object { $_ -and $_.Trim() -ne "" }
    if ($entries -notcontains $CurrentLink) {
        $newPath = (($entries + $CurrentLink) -join ";")
        [Environment]::SetEnvironmentVariable("Path", $newPath, "User")
        Write-Host "[wang] added $CurrentLink to the user PATH (open a new terminal to use it)" -ForegroundColor Yellow
    }
    if (($env:Path.Split(";") -notcontains $CurrentLink)) {
        $env:Path = "$env:Path;$CurrentLink"
    }
}

function Show-Versions {
    $current = Get-CurrentVersion
    $versions = Get-InstalledVersions
    if (-not $versions) {
        Write-Host "没有已安装的版本。运行 install.ps1 安装最新版。" -ForegroundColor Yellow
        return
    }
    foreach ($v in $versions) {
        $mark = if ($v -eq $current) { "*" } else { " " }
        Write-Host ("{0} v{1}" -f $mark, $v)
    }
    Write-Host "`n使用 -Use vX.Y.Z 切换版本。" -ForegroundColor DarkGray
}

function Resolve-Release([string]$Requested) {
    if ($Requested -eq "latest") {
        return Invoke-RestMethod -Uri "$Api/latest" -Headers $Headers -UseBasicParsing
    }
    $v = Normalize-Version $Requested
    return Invoke-RestMethod -Uri "$Api/tags/v$v" -Headers $Headers -UseBasicParsing
}

function Mirror-Urls([string]$Url) {
    switch ($Mirror) {
        "github"  { return @($Url) }
        "ghfast"  { return @("https://ghfast.top/$Url") }
        "ghproxy" { return @("https://gh-proxy.com/$Url") }
        default   { return @($Url, "https://ghfast.top/$Url", "https://gh-proxy.com/$Url") }
    }
}

function Download-File([string]$Url, [string]$OutFile) {
    $errors = @()
    foreach ($candidate in (Mirror-Urls $Url)) {
        try {
            Write-Host "[wang] downloading $candidate" -ForegroundColor DarkGray
            Invoke-WebRequest -Uri $candidate -OutFile $OutFile -UseBasicParsing -TimeoutSec 120
            if ((Test-Path -LiteralPath $OutFile) -and (Get-Item -LiteralPath $OutFile).Length -gt 0) {
                return $candidate
            }
        } catch {
            $errors += "$candidate : $($_.Exception.Message)"
            Remove-Item -LiteralPath $OutFile -Force -ErrorAction SilentlyContinue
        }
    }
    throw "下载失败。尝试过：`n$($errors -join "`n")"
}


# Offline input is an explicitly trusted local filesystem directory, not URL
# metadata. Never use a path from the checksum table to open a file.
function Get-OfflineEntry([string]$Path, [bool]$Directory, [string]$Label) {
    $item = Get-Item -LiteralPath $Path -Force -ErrorAction SilentlyContinue
    if (-not $item -or $item.PSIsContainer -ne $Directory -or
        ($item.Attributes -band [IO.FileAttributes]::ReparsePoint)) {
        throw "$Label 缺失、类型不符或是重解析点。"
    }
    return $item
}

function Resolve-OfflineRelease([string]$Root, [string]$Requested, [string]$Target) {
    $verMatch = [regex]::Match($Requested, '\Av?(?<ver>(?:0|[1-9][0-9]{0,4})(?:\.(?:0|[1-9][0-9]{0,4})){2})\z')
    if (-not $verMatch.Success) { throw "离线安装必须指定精确的 -Version X.Y.Z，不能选择 latest。" }
    if ($Target -cnotin @("x86_64-pc-windows-msvc", "aarch64-pc-windows-msvc")) {
        throw "离线安装不支持当前 Windows 架构。"
    }
    if ([string]::IsNullOrWhiteSpace($Root) -or $Root -notmatch '\A[A-Za-z]:[\\/]' -or $Root.IndexOf(':', 2) -ge 0) {
        throw "-OfflineReleaseRoot 必须是本机固定磁盘上的绝对目录。"
    }
    $full = [IO.Path]::GetFullPath($Root)
    $driveRoot = [IO.Path]::GetPathRoot($full)
    if ([IO.DriveInfo]::new($driveRoot).DriveType -ne [IO.DriveType]::Fixed) {
        throw "-OfflineReleaseRoot 不接受网络盘或其他非固定磁盘。"
    }
    # Check each existing parent before discovering any of its children.
    $dir = Get-OfflineEntry $driveRoot $true "离线发布根目录"
    foreach ($segment in ($full.Substring($driveRoot.Length) -split '[\\/]')) {
        if ($segment) { $dir = Get-OfflineEntry (Join-Path $dir.FullName $segment) $true "离线发布根目录" }
    }
    $ver = $verMatch.Groups["ver"].Value
    $tag = "v$ver"
    $selected = Get-OfflineEntry (Join-Path $dir.FullName $tag) $true "离线发布 $tag"
    if ($selected.Name -cne $tag) { throw "离线发布目录名须精确匹配 $tag。" }
    $assetName = "wang-$ver-$Target.msi"
    $sum = Get-OfflineEntry (Join-Path $selected.FullName "SHA256SUMS") $false "离线 SHA256SUMS"
    $asset = Get-OfflineEntry (Join-Path $selected.FullName $assetName) $false "离线包 $assetName"
    if ($sum.Name -cne "SHA256SUMS" -or $asset.Name -cne $assetName) {
        throw "离线发布文件名须精确匹配 SHA256SUMS 和 $assetName。"
    }
    [pscustomobject]@{
        tag_name = $tag
        is_offline = $true
        assets = @(
            [pscustomobject]@{ name = "SHA256SUMS"; local_file = $sum.FullName }
            [pscustomobject]@{ name = $assetName; local_file = $asset.FullName }
        )
    }
}

function Copy-OfflineReleaseFile([string]$Source, [string]$Destination, [long]$Limit) {
    $null = Get-OfflineEntry $Source $false "离线输入"
    $inputStream = [IO.File]::Open($Source, [IO.FileMode]::Open, [IO.FileAccess]::Read, [IO.FileShare]::Read)
    try {
        if ($inputStream.Length -lt 1 -or $inputStream.Length -gt $Limit) { throw "离线输入为空或超过大小上限。" }
        $output = [IO.File]::Open($Destination, [IO.FileMode]::CreateNew, [IO.FileAccess]::Write, [IO.FileShare]::None)
        try { $inputStream.CopyTo($output) } finally { $output.Dispose() }
    } finally {
        $inputStream.Dispose()
    }
}

function Get-OfflineChecksumEntry([string]$FileName, [string[]]$Rows) {
    $digests = [Collections.Generic.Dictionary[string, string]]::new([StringComparer]::OrdinalIgnoreCase)
    $selected = $null
    foreach ($line in $Rows) {
        if ($line.Length -eq 0) { continue }
        $entry = [regex]::Match($line, '\A(?<hash>[0-9A-Fa-f]{64})[ \t]+(?<name>[A-Za-z0-9][A-Za-z0-9._-]{0,159})\z')
        if (-not $entry.Success) { throw "离线 SHA256SUMS 包含格式无效的行。" }
        $name = $entry.Groups["name"].Value
        $digest = $entry.Groups["hash"].Value.ToLowerInvariant()
        if ($digests.ContainsKey($name) -and $digests[$name] -cne $digest) { throw "离线 SHA256SUMS 中 $name 的摘要冲突。" }
        $digests[$name] = $digest
        if ($name -ceq $FileName) { $selected = $digest }
    }
    if (-not $selected) { throw "离线 SHA256SUMS 中没有 $FileName。" }
    return $selected
}

# Do not copy into an existing version. The staging directory is a sibling of
# the destination; only a fully extracted, named pair can become a new version.
function Publish-OfflinePayload([string]$Extract, [string]$Versions, [string]$Target) {
    $null = Get-OfflineEntry $Extract $true "离线解包根目录"
    $null = Get-OfflineEntry (Join-Path $Extract "Languages") $true "离线解包 Languages"
    $payload = Get-OfflineEntry (Join-Path $Extract "Languages\wang") $true "离线解包 Languages\wang"
    $exe = Get-OfflineEntry (Join-Path $payload.FullName "wang.exe") $false "离线解包 wang.exe"
    $dll = Get-OfflineEntry (Join-Path $payload.FullName "wang_host.dll") $false "离线解包 wang_host.dll"
    if (Get-Item -LiteralPath $Target -Force -ErrorAction SilentlyContinue) {
        throw "离线版本目录已存在，不会覆盖；请使用 -Use 切换该版本。"
    }
    New-Item -ItemType Directory -Force -Path $Versions | Out-Null
    $null = Get-OfflineEntry $Versions $true "安装版本目录"
    $stage = Join-Path $Versions (".wang-stage-" + [guid]::NewGuid().ToString("N"))
    New-Item -ItemType Directory -Path $stage | Out-Null
    try {
        [IO.File]::Copy($exe.FullName, (Join-Path $stage "wang.exe"), $false)
        [IO.File]::Copy($dll.FullName, (Join-Path $stage "wang_host.dll"), $false)
        [IO.Directory]::Move($stage, $Target)
    } finally {
        if ([IO.Directory]::Exists($stage)) {
            [IO.File]::Delete((Join-Path $stage "wang.exe"))
            [IO.File]::Delete((Join-Path $stage "wang_host.dll"))
            [IO.Directory]::Delete($stage, $false)
        }
    }
}

function Get-ReleaseChecksum([string]$FileName, $Release, [string]$SumFile) {
    $sumAsset = $Release.assets | Where-Object { $_.name -eq "SHA256SUMS" } | Select-Object -First 1
    if (-not $sumAsset -or (-not $Release.is_offline -and [string]::IsNullOrWhiteSpace($sumAsset.browser_download_url))) {
        throw "所选 Release 缺少可下载的 SHA256SUMS，不能安装或切换。请用 -Use 切换已安装版本。"
    }
    try {
        try {
            if ($Release.is_offline) {
                Copy-OfflineReleaseFile $sumAsset.local_file $SumFile 1MB
            } else {
                Download-File $sumAsset.browser_download_url $SumFile | Out-Null
            }
        } catch {
            if ($Release.is_offline) { throw "无法暂存离线 SHA256SUMS：$($_.Exception.Message)" }
            throw "无法下载所选 Release 的 SHA256SUMS：$($_.Exception.Message)"
        }
        try {
            $rows = Get-Content -LiteralPath $SumFile -ErrorAction Stop
        } catch {
            if ($Release.is_offline) { throw "无法读取离线 SHA256SUMS：$($_.Exception.Message)" }
            throw "无法读取所选 Release 的 SHA256SUMS：$($_.Exception.Message)"
        }

        if ($Release.is_offline) { return Get-OfflineChecksumEntry $FileName $rows }

        $escaped = [regex]::Escape($FileName)
        $selected = @($rows | Where-Object { $_ -match "\s$escaped\s*$" })
        if ($selected.Count -eq 0) { throw "SHA256SUMS 中没有 $FileName" }
        $digests = @(
            foreach ($line in $selected) {
                $entry = [regex]::Match($line, "^(?<hash>[0-9a-f]{64})\s+$escaped\s*$", "IgnoreCase")
                if (-not $entry.Success) { throw "SHA256SUMS 中 $FileName 的摘要格式无效" }
                $entry.Groups["hash"].Value.ToLowerInvariant()
            }
        )
        $unique = @($digests | Sort-Object -Unique)
        if ($unique.Count -ne 1) { throw "SHA256SUMS 中 $FileName 的摘要冲突" }
        return $unique[0]
    } finally {
        Remove-Item -LiteralPath $SumFile -Force -ErrorAction SilentlyContinue
    }
}

function Verify-PackageChecksum([string]$File, [string]$Expected) {
    $actual = (Get-FileHash -LiteralPath $File -Algorithm SHA256).Hash.ToLowerInvariant()
    if ($Expected -ne $actual) { throw "SHA256 校验失败：期望 $Expected，实际 $actual" }
    Write-Host "[wang] sha256 ok" -ForegroundColor Green
}

if ($List) { Show-Versions; return }
if ($Use) {
    $v = Normalize-Version $Use
    if (-not (Get-InstalledVersions) -contains $v) { throw "版本 v$v 未安装。先运行 install.ps1 -Version v$v" }
    Switch-Current $v
    Ensure-UserPath
    return
}

$arch = [System.Runtime.InteropServices.RuntimeInformation]::OSArchitecture
if ($arch -eq [System.Runtime.InteropServices.Architecture]::Arm64) {
    $target = "aarch64-pc-windows-msvc"
} else {
    $target = "x86_64-pc-windows-msvc"
}
if ($offline) {
    if ($arch -ne [System.Runtime.InteropServices.Architecture]::X64 -and
        $arch -ne [System.Runtime.InteropServices.Architecture]::Arm64) {
        throw "离线安装不支持当前 Windows 架构。"
    }
    $release = Resolve-OfflineRelease $OfflineReleaseRoot $Version $target
} else {
    $release = Resolve-Release $Version
}
$ver = Normalize-Version $release.tag_name
if ([string]::IsNullOrWhiteSpace($ver)) { throw "无法解析 Release 版本" }
$assetName = "wang-$ver-$target.msi"
$asset = $release.assets | Where-Object { $_.name -eq $assetName } | Select-Object -First 1
$assetKind = "msi"
if (-not $offline -and -not $asset -and $arch -eq [System.Runtime.InteropServices.Architecture]::Arm64) {
    Write-Host "[wang] 该版本没有 Windows ARM64 资产，回退到 x64（Windows ARM64 通过 x64 仿真运行）。" -ForegroundColor Yellow
    $target = "x86_64-pc-windows-msvc"
    $assetName = "wang-$ver-$target.msi"
    $asset = $release.assets | Where-Object { $_.name -eq $assetName } | Select-Object -First 1
}
if (-not $offline -and -not $asset) {
    # Historical releases before the MSI switch shipped a zip. Keep them usable.
    $assetName = "wang-$ver-$target.zip"
    $asset = $release.assets | Where-Object { $_.name -eq $assetName } | Select-Object -First 1
    $assetKind = "zip"
}
if (-not $asset) {
    $available = ($release.assets | ForEach-Object { $_.name }) -join ", "
    throw "Release v$ver 没有 $assetName。现有文件：$available"
}

# Release-driven activation requires a usable manifest even for an
# already installed version. The explicit local -Use route stays above.
$sumFile = Join-Path ([System.IO.Path]::GetTempPath()) ("wang-sums-" + [guid]::NewGuid().ToString("N") + ".txt")
$expectedChecksum = Get-ReleaseChecksum $assetName $release $sumFile

$targetDir = Join-Path $VersionsDir ("v" + $ver)
if ($offline -and (Get-Item -LiteralPath $targetDir -Force -ErrorAction SilentlyContinue)) {
    throw "离线版本目录已存在，不会覆盖；请使用 -Use 切换该版本。"
}
if (-not $offline -and (Test-Path -LiteralPath (Join-Path $targetDir "wang.exe")) -and -not $Force) {
    Write-Host "[wang] v$ver 已安装，切换 current。" -ForegroundColor Yellow
    Switch-Current $ver
    Ensure-UserPath
    & (Join-Path $CurrentLink "wang.exe") version
    return
}

if (-not $offline) { New-Item -ItemType Directory -Force -Path $VersionsDir | Out-Null }
$tmp = Join-Path ([System.IO.Path]::GetTempPath()) ("wang-install-" + [guid]::NewGuid().ToString("N"))
New-Item -ItemType Directory -Force -Path $tmp | Out-Null
try {
    $package = Join-Path $tmp $assetName
    if ($offline) {
        Copy-OfflineReleaseFile $asset.local_file $package 1GB
    } else {
        Download-File $asset.browser_download_url $package | Out-Null
    }
    Verify-PackageChecksum $package $expectedChecksum
    if ($assetKind -eq "msi") {
        $extract = Join-Path $tmp "extract"
        New-Item -ItemType Directory -Force -Path $extract | Out-Null
        $msiArgs = @("/a", "`"$package`"", "/qn", "TARGETDIR=`"$extract`"")
        $proc = Start-Process -FilePath "msiexec.exe" -ArgumentList $msiArgs -Wait -PassThru
        if ($proc.ExitCode -ne 0) {
            throw "msiexec /a 解包失败，退出码 $($proc.ExitCode)"
        }
    } else {
        Expand-Archive -LiteralPath $package -DestinationPath $tmp -Force
    }
    if ($offline) {
        Publish-OfflinePayload $extract $VersionsDir $targetDir
    } else {
        $exe = Get-ChildItem -LiteralPath $tmp -Filter "wang.exe" -Recurse | Select-Object -First 1
        if (-not $exe) { throw "安装包中没有 wang.exe" }
        New-Item -ItemType Directory -Force -Path $targetDir | Out-Null
        Copy-Item -LiteralPath $exe.FullName -Destination (Join-Path $targetDir "wang.exe") -Force
        $hostDll = Get-ChildItem -LiteralPath $tmp -Filter "wang_host.dll" -Recurse | Select-Object -First 1
        if ($hostDll) {
            Copy-Item -LiteralPath $hostDll.FullName -Destination (Join-Path $targetDir "wang_host.dll") -Force
        }
    }
    Switch-Current $ver
    Ensure-UserPath
    Write-Host "[wang] installed v$ver to $targetDir" -ForegroundColor Green
    if (-not $offline) { & (Join-Path $CurrentLink "wang.exe") version }
    Write-Host "`n可用版本：`n" -ForegroundColor DarkGray
    Show-Versions
} finally {
    Remove-Item -LiteralPath $tmp -Recurse -Force -ErrorAction SilentlyContinue
}
