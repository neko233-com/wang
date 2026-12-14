#requires -Version 7.0
$ErrorActionPreference = 'Stop'
$root = (Resolve-Path -LiteralPath (Join-Path $PSScriptRoot '../../..')).Path
function Digest([string]$text) {
    [Convert]::ToHexString([Security.Cryptography.SHA256]::HashData([Text.Encoding]::UTF8.GetBytes($text)))
}
$old = Join-Path $root 'crates/wang-cli/tests/support/resumable_task_branch_scope_race.wang'
$new = Join-Path $root 'crates/wang-core/tests/support/typed_unit_branch_scope_race.wang.txt'
$control = [IO.File]::ReadAllText($old).Replace([string][char]13,'')
if ((Digest $control) -cne 'BFE8BDC286E243E0A0A6720A48E602D4731DE1B7CEDE794ED019CF00C8D9B3F4') {
    throw 'Review the original conditional scope control before changing the proof.'
}
$expected = $control.Replace('Task.LaunchResumable(branch, ', 'branch(')
$expected = $expected -creplace '(?m)^( +)let (\w+) = await (\w+)\.Join\(\);$', {
    $indent = $_.Groups[1].Value
    $binding = $_.Groups[2].Value
    $operand = $_.Groups[3].Value
    @(
        "$indent" + "let outcome_$binding = await $operand;"
        "$indent" + "let $binding = match (outcome_$binding) {"
        "$indent    TaskOutcome.Ready() => true,"
        "$indent    TaskOutcome.Cancelled() => false,"
        "$indent    TaskOutcome.Failed() => false"
        "$indent};"
    ) -join [char]10
}
$actual = [IO.File]::ReadAllText($new).Replace([string][char]13,'')
if ($actual -cne $expected -or $actual.Contains('LaunchResumable') -or
    [regex]::Matches($actual,'TaskOutcome.Ready\(\)').Count -ne 4) {
    throw 'Unexpected change to a projection, launch, effect or protocol.'
}
Write-Output "Verified 100-round source, four projections and one scoped start; LF SHA-256 $(Digest $actual)"
