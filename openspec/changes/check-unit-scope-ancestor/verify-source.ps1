#requires -Version 7.0
# Only the start, Ready projection and explicit Join change. Keep the real owner round trip.
$ErrorActionPreference = 'Stop'
$root = (Resolve-Path -LiteralPath (Join-Path $PSScriptRoot '../../..')).Path
$before = Join-Path $root 'crates/wang-cli/tests/support/resumable_task_scope.wang'
$after = Join-Path $root 'crates/wang-core/tests/support/typed_unit_scope_ancestor.wang.txt'
$source = [IO.File]::ReadAllText($before).Replace("`r", "")
$digest = [Convert]::ToHexString([Security.Cryptography.SHA256]::HashData([Text.Encoding]::UTF8.GetBytes($source)))
if ($digest -cne '818A6EB8C29616C0B39BBB6D883F43CD2E0247C3A849763759D14047EA4DA77C') {
    throw 'Review the changed scope control before migrating it.'
}
$helper = $source.Substring($source.IndexOf('fn empty()'))
$helper = $helper.Substring(0, $helper.IndexOf('async fn suspended('))
$body = $source.Substring($source.IndexOf('async fn constrained('))
$body = $body.Substring(0, $body.IndexOf('async fn drain_leaf('))
$expected = $helper + $body + "fn main() {`n    exercise_ancestor();`n}`n"
$expected = $expected.Replace('Task.LaunchResumable(constrained, ready, own, answer)', 'constrained(ready, own, answer)')
$lines = @(
    '    let outcome_a = await ready;'
    '    let a = match (outcome_a) {'
    '        TaskOutcome.Ready() => true,'
    '        TaskOutcome.Cancelled() => false,'
    '        TaskOutcome.Failed() => false'
    '    };'
)
$expected = $expected.Replace('    let a = await ready.Join();', ($lines -join "`n"))
$expected = $expected.Replace('    let b = await ancestor.Await();', '    let b = ancestor.Join();')
$actual = [IO.File]::ReadAllText($after).Replace("`r", "")
if ($expected -cne $actual -or $actual -match 'LaunchResumable|await ancestor') {
    throw 'The extracted positive case must use an explicit Join, not a second await or an invented bool.'
}
$hash = [Convert]::ToHexString([Security.Cryptography.SHA256]::HashData([Text.Encoding]::UTF8.GetBytes($actual)))
Write-Output "verified ancestor only: original self handle, single typed wait, explicit synchronous Join and exact assertions; LF SHA-256 $hash"
