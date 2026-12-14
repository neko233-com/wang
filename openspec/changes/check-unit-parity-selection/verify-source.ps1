#requires -Version 7.0
$ErrorActionPreference = 'Stop'
$root = (Resolve-Path -LiteralPath (Join-Path $PSScriptRoot '../../..')).Path
function Digest([string]$text) {
    [Convert]::ToHexString([Security.Cryptography.SHA256]::HashData([Text.Encoding]::UTF8.GetBytes($text)))
}
$old = Join-Path $root "crates/wang-cli/tests/support/resumable_task_alternating_workers.wang"
$new = Join-Path $root "crates/wang-core/tests/support/typed_unit_alternating_workers.wang.txt"
$control = [IO.File]::ReadAllText($old).Replace([string][char]13,'')
if ((Digest $control) -cne '6E7ECD64C4D38C64DBB52602CB7B0B0E96106CE4FF8ABF5B33BE6EB8D9FD7128') {
    throw 'review changed alternating worker control first'
}
$expected = $control -creplace 'Task\.LaunchResumable\(alternate, ', 'alternate('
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
    [regex]::Matches($actual,'let pending = alternate\(').Count -ne 1 -or
    [regex]::Matches($actual,'TaskOutcome\.Ready\(\)').Count -ne 3 -or
    [regex]::Matches($actual,'await match \(').Count -ne 1) {
    throw 'unexpected alternating worker source, effect order or projection'
}
Write-Output "alternating_workers verified 3 projections and one direct start; LF SHA-256 $(Digest $actual)"
