#requires -Version 7.0
# Only the launch and await change. No extra joins, sleeps or channel operations.
$ErrorActionPreference = 'Stop'
$root = (Resolve-Path -LiteralPath (Join-Path $PSScriptRoot '../../..')).Path
$before = Join-Path $root 'crates/wang-cli/tests/support/resumable_task_scope_race.wang'
$after = Join-Path $root 'crates/wang-core/tests/support/typed_unit_scope_race.wang.txt'
$source = [IO.File]::ReadAllText($before).Replace("`r", "")
$digest = [Convert]::ToHexString([Security.Cryptography.SHA256]::HashData([Text.Encoding]::UTF8.GetBytes($source)))
if ($digest -cne '30A71F2B0997EF58E7322B865A85C1D338ACBC701649AF04B019F17EE95F7176') {
    throw 'Review the changed scoped race control before migrating it.'
}
$expected = $source.Replace('Task.LaunchResumable(continuation, target, effects)', 'continuation(target, effects)')
$lines = @(
    '    let outcome_ok = await target;'
    '    let ok = match (outcome_ok) {'
    '        TaskOutcome.Ready() => true,'
    '        TaskOutcome.Cancelled() => false,'
    '        TaskOutcome.Failed() => false'
    '    };'
)
$expected = $expected.Replace('    let ok = await target.Join();', ($lines -join "`n"))
if ($expected -cne [IO.File]::ReadAllText($after).Replace("`r", "") -or $expected -match 'LaunchResumable|await [^;]+\(') {
    throw 'Invalid C1 source migration'
}
Write-Output 'verified C1 scope_race: 1 scoped parent, 1 direct child send, 1 wait, 100 iterations'
