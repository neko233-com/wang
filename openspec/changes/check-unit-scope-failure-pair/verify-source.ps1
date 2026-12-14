#requires -Version 7.0
# Only the launch and await change. No extra joins, sleeps or channel operations.
$ErrorActionPreference = 'Stop'
$root = (Resolve-Path -LiteralPath (Join-Path $PSScriptRoot '../../..')).Path
$before = Join-Path $root 'crates/wang-cli/tests/support/resumable_task_scope.wang'
$after = Join-Path $root 'crates/wang-core/tests/support/typed_unit_scope_failure.wang.txt'
$source = [IO.File]::ReadAllText($before).Replace("`r", "")
$digest = [Convert]::ToHexString([Security.Cryptography.SHA256]::HashData([Text.Encoding]::UTF8.GetBytes($source)))
if ($digest -cne '818A6EB8C29616C0B39BBB6D883F43CD2E0247C3A849763759D14047EA4DA77C') {
    throw 'Review the changed scope control before migrating it.'
}
# Preserve the full failure exercise and its original order of effects.
$helpers = $source.Substring(0, $source.IndexOf('async fn suspended('))
$exercise = $source.Substring($source.IndexOf('async fn nested_panic('))
$exercise = $exercise.Substring(0, $exercise.IndexOf('async fn constrained('))
$expected = $helpers + $exercise + "fn main() {`n    exercise_failure();`n}`n"
$expected = $expected.Replace('Task.LaunchResumable(resumed_parent, first, target)', 'resumed_parent(first, target)')
$expected = $expected.Replace('Task.LaunchResumable(nested_panic, target)', 'nested_panic(target)')
foreach ($operand in @('target', 'first')) {
    $lines = @(
        "    let outcome_ok = await $operand;"
        '    let ok = match (outcome_ok) {'
        '        TaskOutcome.Ready() => true,'
        '        TaskOutcome.Cancelled() => false,'
        '        TaskOutcome.Failed() => false'
        '    };'
    )
    $expected = $expected.Replace("    let ok = await $operand.Join();", ($lines -join "`n"))
}
$actual = [IO.File]::ReadAllText($after).Replace("`r", "")
if ($expected -cne $actual -or $expected -match 'LaunchResumable|await [^;]+\(') {
    throw 'Invalid nested failure observer transformation'
}
$hash = [Convert]::ToHexString([Security.Cryptography.SHA256]::HashData([Text.Encoding]::UTF8.GetBytes($actual)))
Write-Output "verified failure only: two direct starts, two ordered observers, original gates and assertions; LF SHA-256 $hash"
