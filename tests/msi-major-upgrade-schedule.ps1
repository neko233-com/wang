# Source-only check. Reads the tracked WXS; no build, payload, COM or installer.
[CmdletBinding()]
param()

$ErrorActionPreference = 'Stop'
$path = Join-Path (Split-Path -Parent $PSScriptRoot) 'deploy/wang.msi.wxs'
if ([System.IO.FileInfo]::new($path).Length -gt 65536) {
    throw 'Wang MSI source exceeds the size of the expected single-package fixture.'
}

$text = [IO.File]::ReadAllText($path, [Text.UTF8Encoding]::new($false, $true)).Replace("`r`n", "`n")
$settings = [System.Xml.XmlReaderSettings]::new()
$settings.DtdProcessing = [System.Xml.DtdProcessing]::Prohibit
$settings.XmlResolver = $null
$settings.MaxCharactersInDocument = 65536
$document = [System.Xml.XmlDocument]::new()
$document.XmlResolver = $null
$source = [System.IO.StringReader]::new($text)
$reader = [System.Xml.XmlReader]::Create($source, $settings)
try {
    $document.Load($reader)
} finally {
    $reader.Dispose()
    $source.Dispose()
}

$namespaces = [System.Xml.XmlNamespaceManager]::new($document.NameTable)
$namespaces.AddNamespace('w', 'http://wixtoolset.org/schemas/v4/wxs')
$upgrades = @($document.SelectNodes('/w:Wix/w:Package/w:MajorUpgrade', $namespaces))
if ($upgrades.Count -ne 1 -or $upgrades[0].Attributes.Count -ne 2 -or
    $upgrades[0].GetAttribute('AllowDowngrades') -cne 'yes' -or
    $upgrades[0].GetAttribute('Schedule') -cne 'afterInstallInitialize') {
    throw 'Expected one WiX major upgrade with downgrades allowed and removal after InstallInitialize.'
}
'MSI major upgrade authored inside the transaction'

# Removing only the new attribute must recover W70's full LF-normalized source.
# Any future authored package shape change requires reviewing this separate baseline.
$attribute = ' Schedule="afterInstallInitialize"'
if ([regex]::Matches($text, [regex]::Escape($attribute)).Count -ne 1) {
    throw 'The new Schedule attribute must be the only occurrence of its source spelling.'
}
$baselineBytes = [Text.Encoding]::UTF8.GetBytes($text.Replace($attribute, ''))
$baselineHash = [Convert]::ToHexString([Security.Cryptography.SHA256]::HashData($baselineBytes))
if ($baselineHash -cne 'A79B600076D3DBE9714FA26328B36507356C328B25107F1A1B856212322718B3') {
    throw 'MSI authored shape outside the new schedule changed; review package identity, path, payload and CAB.'
}
'MSI package shape otherwise unchanged'
