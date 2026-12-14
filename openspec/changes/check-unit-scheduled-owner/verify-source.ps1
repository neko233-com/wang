#requires -Version 7.0
$ErrorActionPreference = 'Stop'
$root = (Resolve-Path -LiteralPath (Join-Path $PSScriptRoot '../../..')).Path
function Digest([string]$text) {
    [Convert]::ToHexString([Security.Cryptography.SHA256]::HashData([Text.Encoding]::UTF8.GetBytes($text)))
}
$old = Join-Path $root "crates/wang-cli/tests/support/resumable_task_scheduled_workers.wang"
$new = Join-Path $root "crates/wang-core/tests/support/typed_unit_scheduled_workers.wang.txt"
$control = [IO.File]::ReadAllText($old).Replace([string][char]13,'')
if ((Digest $control) -cne 'E77598BC38D9B990B7FD33A7E0E2EE494EE1C03D61DD1F5CCD9B43FD2B8BFDD9') {
    throw 'review changed scheduled worker control first'
}
$expected = $control -creplace 'Task\.LaunchResumable\(scheduled, ', 'scheduled('
$expected = $expected -creplace '(?m)^( +)let (\w+) = await (?:(\w+)\.Join\(\)|Task\.Join\((match \([^\n]+\) \{[^}]+\})\));$', {
    $indent = $_.Groups[1].Value
    $binding = $_.Groups[2].Value
    $operand = $_.Groups[3].Value + $_.Groups[4].Value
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
    [regex]::Matches($actual,'let pending = scheduled\(').Count -ne 1 -or
    [regex]::Matches($actual,'(?m)^    scheduled\(first, left, right, last\);$').Count -ne 1 -or
    [regex]::Matches($actual,'Task\.Launch\(parent, a, l, held, z\)').Count -ne 1 -or
    [regex]::Matches($actual,'TaskOutcome\.Ready\(\)').Count -ne 3 -or
    [regex]::Matches($actual,'await match \(').Count -ne 1) {
    throw 'unexpected scheduled worker source, effect order or projection'
}
Write-Output "scheduled_workers verified 3 projections and one direct binding, one ordinary parent and one discarded child start; LF SHA-256 $(Digest $actual)"
