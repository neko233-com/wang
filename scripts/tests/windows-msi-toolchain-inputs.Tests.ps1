# Source-only fixture: tests inventory and version predicates without launching tools.
$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest
$tokens = $null
$errors = $null
$script = [Management.Automation.Language.Parser]::ParseFile(
    (Join-Path $PSScriptRoot '../verify-windows-msi-toolchain.ps1'), [ref]$tokens, [ref]$errors)
if (@($errors).Count) { throw ($errors | Out-String) }
foreach ($f in $script.EndBlock.Statements) {
    if ($f -is [Management.Automation.Language.FunctionDefinitionAst]) {
        . ([scriptblock]::Create($f.Extent.Text))
    }
}
function Reject([scriptblock]$Action) {
    try { & $Action } catch { return }
    throw 'Expected refusal'
}
$root = Join-Path ([IO.Path]::GetTempPath()) ('wang-msi-input-test-' + [Guid]::NewGuid().ToString('N'))
$d = [IO.Directory]::CreateDirectory($root)
try {
    [IO.File]::WriteAllBytes((Join-Path $root 'z'), [byte[]]@())
    [IO.File]::WriteAllBytes((Join-Path $root 'A'), [byte[]]@(97, 98, 99))
    $p = Get-ToolchainInventory (Get-PlainToolchainRoot $root)
    $pin = '95DADB1CBC2B8340C2A6E9210120E61C4E497E5AADA6A4E757DE690E6BAF912F'
    if ($p.Files.Count -ne 2 -or $p.Bytes -ne 3 -or $p.Sha256 -cne $pin) { throw 'Unexpected canonical inventory' }
    Assert-ToolchainTree $p $pin 'fixture' @('A', 'z')
    Reject { Assert-ToolchainTree $p ('A' * 64) 'fixture' @('A') }
    Reject { Assert-ToolchainTree $p $pin 'fixture' @('missing') }
    Assert-WixRelease '5.0.2+123abcd'
    Reject { Assert-WixRelease '5.0.2-preview' }
    Reject { Assert-WixRelease '7.0.1+642f1a0' }
    [IO.File]::AppendAllText((Join-Path $root 'A'), 'd')
    Reject { Assert-ToolchainTree (Get-ToolchainInventory $d) $pin 'fixture' @('A','z') }
} finally {
    # No recursive cleanup; this fixture owns only these two literal leaves.
    [IO.File]::Delete((Join-Path $root 'A'))
    [IO.File]::Delete((Join-Path $root 'z'))
    [IO.Directory]::Delete($root)
}
