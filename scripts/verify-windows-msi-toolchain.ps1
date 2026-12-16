# Read-only admission of portable packaging inputs. Does not execute WiX or .NET.
[CmdletBinding()]
param(
    [Parameter(Mandatory)][string]$WixRoot,
    [Parameter(Mandatory)][string]$DotNetRoot,
    [Parameter(Mandatory)][ValidatePattern('^[A-Fa-f0-9]{64}$')][string]$WixTreeSha256,
    [Parameter(Mandatory)][ValidatePattern('^[A-Fa-f0-9]{64}$')][string]$DotNetTreeSha256,
    [Parameter(Mandatory)][ValidatePattern('^(0|[1-9]\d*)\.(0|[1-9]\d*)\.(0|[1-9]\d*)$')][string]$DotNetVersion
)

Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'

function Get-PlainToolchainRoot([string]$Path) {
    if ($Path -cnotmatch '^[A-Za-z]:\\' -or $Path.Substring(2).Contains(':')) {
        throw 'Toolchain roots must be absolute local drive paths'
    }
    $root = Get-Item -LiteralPath ([IO.Path]::GetFullPath($Path)) -Force
    if ($root -isnot [IO.DirectoryInfo] -or $null -eq $root.Parent) {
        throw 'Toolchain roots must be actual non-volume-root directories'
    }
    if ([IO.DriveInfo]::new($root.Root.FullName).DriveType -ne [IO.DriveType]::Fixed) {
        throw 'Toolchain roots must be on a fixed local volume'
    }
    for ($at = $root; $null -ne $at; $at = $at.Parent) {
        if ($at.Attributes -band [IO.FileAttributes]::ReparsePoint) {
            throw 'Toolchain roots or ancestors cannot be reparse points'
        }
    }
    return $root
}

function Get-ToolchainInventory($Root) {
    $pending = [Collections.Generic.Queue[IO.DirectoryInfo]]::new()
    $pending.Enqueue($Root)
    $names = [Collections.Generic.Dictionary[string,string]]::new([StringComparer]::OrdinalIgnoreCase)
    $count = 0
    $total = 0L
    while ($pending.Count -gt 0) {
        $dir = $pending.Dequeue()
        foreach ($entry in $dir.EnumerateFileSystemInfos()) {
            if (++$count -gt 4096) { throw 'Too many portable toolchain entries' }
            $rel = $entry.FullName.Substring($Root.FullName.TrimEnd('\').Length + 1).Replace('\', '/')
            if ($rel.Length -gt 512 -or $rel -cnotmatch '^[A-Za-z0-9._+-]+(/[A-Za-z0-9._+-]+)*$' -or
                ($entry.Attributes -band [IO.FileAttributes]::ReparsePoint)) {
                throw "Unsupported portable toolchain entry: $rel"
            }
            if ($entry -is [IO.DirectoryInfo]) {
                $pending.Enqueue($entry)
            } elseif ($entry -is [IO.FileInfo]) {
                $file = [IO.File]::Open($entry.FullName, [IO.FileMode]::Open, [IO.FileAccess]::Read, [IO.FileShare]::Read)
                try {
                    $total += $file.Length
                    if ($total -gt 512MB) { throw 'Portable toolchain byte limit exceeded' }
                    $names.Add($rel, (Get-FileHash -InputStream $file -Algorithm SHA256).Hash)
                } finally { $file.Dispose() }
            } else { throw "Unexpected portable toolchain entry: $rel" }
        }
    }
    $paths = [string[]]@($names.Keys)
    [Array]::Sort($paths, [StringComparer]::Ordinal)
    $manifest = (@($paths | ForEach-Object { "$($names[$_])  $_" }) -join "`n") + "`n"
    $sha = [Security.Cryptography.SHA256]::Create()
    try {
        $digest = [BitConverter]::ToString($sha.ComputeHash([Text.Encoding]::UTF8.GetBytes($manifest))).Replace('-', '')
    } finally { $sha.Dispose() }
    return [pscustomobject]@{ Sha256 = $digest; Files = $names; Bytes = $total }
}

function Assert-ToolchainTree($Inventory, [string]$Expected, [string]$Role, [string[]]$Required) {
    if ($Inventory.Sha256 -cne $Expected.ToUpperInvariant()) { throw "$Role tree SHA-256 differs from the approved pin" }
    foreach ($file in $Required) {
        if (!$Inventory.Files.ContainsKey($file)) { throw "$Role tree lacks $file" }
    }
}

function Assert-WixRelease([string]$Actual) {
    if ($Actual -cnotmatch '^5\.0\.2(\+[A-Za-z0-9.-]+)?$') {
        throw 'The pinned portable WiX assembly must identify itself as release 5.0.2'
    }
}

$wix = Get-PlainToolchainRoot $WixRoot
$dotnet = Get-PlainToolchainRoot $DotNetRoot
$wixPath = $wix.FullName.TrimEnd('\') + '\'
$dotnetPath = $dotnet.FullName.TrimEnd('\') + '\'
if ($wixPath.StartsWith($dotnetPath, [StringComparison]::OrdinalIgnoreCase) -or
    $dotnetPath.StartsWith($wixPath, [StringComparison]::OrdinalIgnoreCase)) {
    throw 'WiX and .NET roots must be disjoint'
}
$wixInventory = Get-ToolchainInventory $wix
$runtimeInventory = Get-ToolchainInventory $dotnet
Assert-ToolchainTree $wixInventory $WixTreeSha256 'WiX' @('wix.exe', 'wix.dll', 'wix.deps.json', 'wix.runtimeconfig.json')
$shared = "shared/Microsoft.NETCore.App/$DotNetVersion"
Assert-ToolchainTree $runtimeInventory $DotNetTreeSha256 '.NET' @(
    'dotnet.exe', "host/fxr/$DotNetVersion/hostfxr.dll", "$shared/hostpolicy.dll",
    "$shared/coreclr.dll", "$shared/Microsoft.NETCore.App.deps.json"
)
$wixVersion = [Diagnostics.FileVersionInfo]::GetVersionInfo((Join-Path $wix.FullName 'wix.dll')).ProductVersion
Assert-WixRelease $wixVersion

[ordered]@{
    schema = 'wang-msi-toolchain-inputs/1'
    wix = [ordered]@{ root = $wix.FullName; sha256 = $wixInventory.Sha256; version = $wixVersion }
    dotnet = [ordered]@{ root = $dotnet.FullName; sha256 = $runtimeInventory.Sha256; version = $DotNetVersion }
    executed = $false
    ready_to_build = $false
} | ConvertTo-Json -Depth 4 -Compress
