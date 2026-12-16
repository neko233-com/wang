#requires -Version 7.4
# Synthetic mapping only: no package, compilation, MSI API, installer or guest.
Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'
$t = $null; $err = $null
$ast = [Management.Automation.Language.Parser]::ParseFile(
    (Join-Path $PSScriptRoot '../export-windows-msi-tables.ps1'), [ref]$t, [ref]$err)
if (@($err).Count) { throw ($err | Out-String) }
$f = @($ast.EndBlock.Statements | Where-Object {
    $_ -is [Management.Automation.Language.FunctionDefinitionAst] -and $_.Name -ceq 'ConvertTo-MsiTableEvidence'
})
if ($f.Count -ne 1) { throw 'Wrong exact mapper fixture scope' }
. ([scriptblock]::Create($f[0].Extent.Text))

function Synthetic([switch]$Fault) {
    $e = [Collections.Generic.Dictionary[string, int]]::new([StringComparer]::Ordinal)
    $e.Add('InstallInitialize', 1500); $e.Add('RemoveExistingProducts', 1501); $e.Add('InstallFinalize', 6600)
    $f = $null
    if ($Fault) {
        $e.Add('WangAcceptanceRollbackFault', 1502)
        $f = [pscustomobject]@{
            Action = 'WangAcceptanceRollbackFault'; Type = 19; Source = $null; Target = 'WANG_ACCEPTANCE_ROLLBACK_FAULT'
        }
    }
    return [pscustomobject]@{
        Product = '{00000000-0000-0000-0000-000000000001}'; Version = '1.2.3'
        Upgrade = '{62177FD4-EE27-410F-A1FD-F8F04350888F}'; Execution = $e; Fault = $f
    }
}

function Reject([scriptblock]$Attempt, [string]$Expected) {
    try { $null = & $Attempt } catch {
        if ($_.Exception.Message -cne $Expected) { throw }
        return
    }
    throw "Missing expected refusal: $Expected"
}

$pin = 'A' * 64
foreach ($role in 'baseline', 'candidate') {
    $r = ConvertTo-MsiTableEvidence (Synthetic) $role $pin
    if ($r.package_sha256 -cne $pin -or $r.version -cne '1.2.3' -or
        ($r.execution.Keys -join '|') -cne 'InstallInitialize|RemoveExistingProducts|InstallFinalize' -or
        $null -ne $r.fault_action) { throw 'Wrong exact release row export' }
}
$r = ConvertTo-MsiTableEvidence (Synthetic -Fault) 'fault' $pin
if (($r.Keys -join '|') -cne 'package_sha256|product|version|upgrade_code|execution|fault_action' -or
    $r.execution['WangAcceptanceRollbackFault'] -ne 1502 -or $r.fault_action.type -ne 19 -or
    $null -ne $r.fault_action.source) { throw 'Wrong exact fault row export' }
Reject { ConvertTo-MsiTableEvidence (Synthetic -Fault) 'candidate' $pin } 'Release MSI contains the reserved evidence-only fault'
$bad = Synthetic -Fault; $bad.Fault = $null
Reject { ConvertTo-MsiTableEvidence $bad 'baseline' $pin } 'Release MSI contains the reserved evidence-only fault'
$bad = Synthetic -Fault; [void]$bad.Execution.Remove('WangAcceptanceRollbackFault')
Reject { ConvertTo-MsiTableEvidence $bad 'fault' $pin } 'Missing MSI sequence row: WangAcceptanceRollbackFault'
$bad = Synthetic -Fault; $bad.Fault.Source = ''
Reject { ConvertTo-MsiTableEvidence $bad 'fault' $pin } 'Wrong exact Type 19 fault row'
$bad = Synthetic -Fault; $bad.Execution['WangAcceptanceRollbackFault'] = 1501
Reject { ConvertTo-MsiTableEvidence $bad 'fault' $pin } 'Wrong MSI rollback transaction order'
$bad = Synthetic; $bad.Version = '1.2.65536'
Reject { ConvertTo-MsiTableEvidence $bad 'candidate' $pin } 'MSI ProductVersion fields exceed the rollback evidence envelope'
$bad = Synthetic; $bad.Upgrade = '{00000000-0000-0000-0000-000000000002}'
Reject { ConvertTo-MsiTableEvidence $bad 'candidate' $pin } 'Wrong MSI ProductCode or Wang UpgradeCode'
