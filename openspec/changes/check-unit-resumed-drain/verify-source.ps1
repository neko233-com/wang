#requires -Version 7.0
# Only the launch and await change. No extra joins, sleeps or channel operations.
$ErrorActionPreference = 'Stop'
$root = (Resolve-Path -LiteralPath (Join-Path $PSScriptRoot '../../..')).Path
$before = Join-Path $root 'crates/wang-cli/tests/support/resumable_task_scope.wang'
$after = Join-Path $root 'crates/wang-core/tests/support/typed_unit_scope_drain.wang.txt'
$source = [IO.File]::ReadAllText($before).Replace("`r", "")
$digest = [Convert]::ToHexString([Security.Cryptography.SHA256]::HashData([Text.Encoding]::UTF8.GetBytes($source)))
if ($digest -cne '818A6EB8C29616C0B39BBB6D883F43CD2E0247C3A849763759D14047EA4DA77C') {
    throw 'Review the changed scope control before migrating it.'
}
# Retain the two prerequisite workers, nested drain and original main suffix.
$helpers = $source.Substring(0, $source.IndexOf('async fn suspended('))
$drain = $source.Substring($source.IndexOf('async fn drain_leaf('))
$main = $drain.Substring($drain.IndexOf('fn main() {'))
$expected = $helpers + $drain.Substring(0, $drain.IndexOf('fn main() {')) + "fn main() {`n" + $main.Substring($main.IndexOf('    let ready:'))
$expected = $expected.Replace('Task.LaunchResumable(drain_parent, started, target, announced)', 'drain_parent(started, target, announced)')
$expected = $expected.Replace('Task.LaunchResumable(drain_leaf, target)', 'drain_leaf(target)')
foreach ($projection in @(@('completed', 'target'), @('ready', 'started'))) {
    $name, $operand = $projection
    $lines = @(
        "    let outcome_$name = await $operand;"
        "    let $name = match (outcome_$name) {"
        '        TaskOutcome.Ready() => true,'
        '        TaskOutcome.Cancelled() => false,'
        '        TaskOutcome.Failed() => false'
        '    };'
    )
    $expected = $expected.Replace("    let $name = await $operand.Join();", ($lines -join "`n"))
}
$actual = [IO.File]::ReadAllText($after).Replace("`r", "")
if ($expected -cne $actual -or $expected -match 'LaunchResumable|await [^;]+\(') {
    throw 'Invalid nested Unit drain transformation'
}
$hash = [Convert]::ToHexString([Security.Cryptography.SHA256]::HashData([Text.Encoding]::UTF8.GetBytes($actual)))
Write-Output "verified drain only: two direct starts, two Unit waits, unchanged root gate and announcement; LF SHA-256 $hash"
