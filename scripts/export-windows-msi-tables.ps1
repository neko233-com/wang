#requires -Version 7.4
[CmdletBinding()]
param(
    [Parameter(Mandatory)][string]$Package,
    [Parameter(Mandatory)][ValidatePattern('\A[A-Fa-f0-9]{64}\z')][string]$ApprovedPackageSha256,
    [Parameter(Mandatory)][ValidateSet('baseline', 'candidate', 'fault')][string]$Role
)
Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'

function Get-MsiPackageFile([string]$Path) {
    if ($Path -cnotmatch '^[A-Za-z]:\\' -or $Path.Substring(2).Contains(':')) {
        throw 'MSI evidence package must be an absolute local drive path'
    }
    $file = Get-Item -LiteralPath ([IO.Path]::GetFullPath($Path)) -Force
    if ($file -isnot [IO.FileInfo] -or $file.Extension -ine '.msi' -or
        [IO.DriveInfo]::new($file.Directory.Root.FullName).DriveType -ne [IO.DriveType]::Fixed) {
        throw 'MSI evidence package must be a file on a fixed local volume'
    }
    for ($at = $file; $null -ne $at; $at = $(if ($at -is [IO.FileInfo]) { $at.Directory } else { $at.Parent })) {
        if ($at.Attributes -band [IO.FileAttributes]::ReparsePoint) {
            throw 'MSI evidence package or ancestor is a reparse point'
        }
    }
    return $file
}

function ConvertTo-MsiTableEvidence($Rows, [string]$Role, [string]$PackageSHA) {
    $family = '{62177FD4-EE27-410F-A1FD-F8F04350888F}'
    $product = $Rows.Product
    if ($product -cnotmatch '\A\{[0-9A-F]{8}(?:-[0-9A-F]{4}){3}-[0-9A-F]{12}\}\z' -or $Rows.Upgrade -cne $family) {
        throw 'Wrong MSI ProductCode or Wang UpgradeCode'
    }
    $version = $Rows.Version
    if ($version -cnotmatch '\A(?:0|[1-9][0-9]{0,4})(?:\.(?:0|[1-9][0-9]{0,4})){2}\z') {
        throw 'MSI ProductVersion must have three canonical numeric fields'
    }
    $parts = $version.Split('.')
    if ([int]$parts[0] -gt 255 -or [int]$parts[1] -gt 255 -or [int]$parts[2] -gt 65535) {
        throw 'MSI ProductVersion fields exceed the rollback evidence envelope'
    }

    $faultName = 'WangAcceptanceRollbackFault'
    $sequence = @('InstallInitialize', 'RemoveExistingProducts')
    $faultAction = $null
    if ($Role -eq 'fault') {
        $sequence += @($faultName)
        $f = $Rows.Fault
        if ($null -eq $f -or $f.Action -cne $faultName -or $f.Type -isnot [int] -or $f.Type -ne 19 -or
            $null -ne $f.Source -or $f.Target -cne 'WANG_ACCEPTANCE_ROLLBACK_FAULT') {
            throw 'Wrong exact Type 19 fault row'
        }
        $faultAction = [ordered]@{ action = $f.Action; type = $f.Type; source = $null; target = $f.Target }
    } elseif ($null -ne $Rows.Fault -or $Rows.Execution.ContainsKey($faultName)) {
        throw 'Release MSI contains the reserved evidence-only fault'
    }
    $sequence += @('InstallFinalize')
    $previous = 0
    $execution = [ordered]@{}
    foreach ($action in $sequence) {
        if (!$Rows.Execution.ContainsKey($action)) { throw "Missing MSI sequence row: $action" }
        $number = $Rows.Execution[$action]
        if ($number -isnot [int] -or $number -le $previous -or $number -gt 32767) {
            throw 'Wrong MSI rollback transaction order'
        }
        $execution[$action] = $number
        $previous = $number
    }
    if ($Rows.Execution.Count -ne $execution.Count) { throw 'Unexpected selected MSI sequence row' }
    return [ordered]@{
        package_sha256 = $PackageSHA
        product = $product
        version = $version
        upgrade_code = $Rows.Upgrade
        execution = $execution
        fault_action = $faultAction
    }
}

if (!$IsWindows) { throw 'MSI database evidence export is Windows-only' }
$file = Get-MsiPackageFile $Package
$h = [IO.File]::Open($file.FullName, [IO.FileMode]::Open, [IO.FileAccess]::Read, [IO.FileShare]::Read)
try {
    if ($h.Length -lt 512 -or $h.Length -gt 512MB) { throw 'MSI database size outside evidence limits' }
    $magic = [byte[]]::new(8); $h.ReadExactly($magic); $h.Position = 0
    if ([Convert]::ToHexString($magic) -cne 'D0CF11E0A1B11AE1') { throw 'Missing MSI compound storage signature' }
    $digest = [Convert]::ToHexString([Security.Cryptography.SHA256]::HashData($h))
    if ($digest -cne $ApprovedPackageSha256.ToUpperInvariant()) { throw 'MSI differs from externally approved SHA-256 pin' }

    if ('WangMsiEvidenceTablesV1' -as [type]) { throw 'Use a fresh PowerShell process for exactly one pinned MSI package' }
    Add-Type -LiteralPath (Join-Path $PSScriptRoot 'lib/windows_msi_evidence_tables.cs')
    $rows = [WangMsiEvidenceTablesV1]::Read($file.FullName)
    $result = ConvertTo-MsiTableEvidence $rows $Role $digest
    $h.Position = 0
    if ([Convert]::ToHexString([Security.Cryptography.SHA256]::HashData($h)) -cne $digest) {
        throw 'MSI bytes changed during evidence read'
    }
    $json = $result | ConvertTo-Json -Depth 6 -Compress
} finally { $h.Dispose() }
# Emit only after the entire read and validation passed; caller owns any file publication.
$json
