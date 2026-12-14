#requires -Version 7.0
# Read-only. Verify the complete migration without executing Wang code.
$ErrorActionPreference = 'Stop'
$root = (Resolve-Path -LiteralPath (Join-Path $PSScriptRoot '../../..')).Path
$before = Join-Path $root 'crates/wang-cli/tests/support/resumable_task_sequence_limit.wang'
$after = Join-Path $root 'crates/wang-core/tests/support/typed_unit_sequence_limit.wang.txt'
$source = [IO.File]::ReadAllText($before).Replace("`r", "")
$digest = [Convert]::ToHexString([Security.Cryptography.SHA256]::HashData([Text.Encoding]::UTF8.GetBytes($source)))
if ($digest -cne '8F1817E990B5FB197E4494797802D9829EAD64DEC420F505E6A9BC8FDDCC0877') {
    throw 'Review the changed sequence_limit control before migrating it.'
}
$expected = $source.Replace('Task.LaunchResumable(maximum, upstream);', 'maximum(upstream);')
foreach ($i in 0..7) {
    $lines = @(
        "    let outcome_a$i = await target;"
        "    let a$i = match (outcome_a$i) {"
        '        TaskOutcome.Ready() => true,'
        '        TaskOutcome.Cancelled() => false,'
        '        TaskOutcome.Failed() => false'
        '    };'
    )
    $expected = $expected.Replace("    let a$i = await target.Join();", ($lines -join "`n"))
}
if ($expected -cne [IO.File]::ReadAllText($after).Replace("`r", "") -or $expected -match 'LaunchResumable|await [^;]+\(') {
    throw 'Migration changed more than the root call and eight nominal projections.'
}
Write-Output 'verified B3 sequence_limit: 1 discarded start, 8 waits'
