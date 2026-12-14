#requires -Version 7.0
$ErrorActionPreference = 'Stop'
$root = (Resolve-Path -LiteralPath (Join-Path $PSScriptRoot '../../..')).Path
function Digest([string]$text) {
    [Convert]::ToHexString([Security.Cryptography.SHA256]::HashData([Text.Encoding]::UTF8.GetBytes($text)))
}
function Source([string]$path) {
    [IO.File]::ReadAllText((Join-Path $root $path)).Replace(([string][char]13 + [char]10), [string][char]10)
}
$original = Source 'crates/wang-cli/tests/support/resumable_local_deadline_workers.wang'
if ((Digest $original) -cne 'F40EDA2B3002498BBE2972217BA190DEFC1BDB30F7DCBD4230726FFDBCD665EE') {
    throw 'review the changed local deadline control first'
}
$projection = @(
    '    let outcome_ready = await deadline;'
    '    let ready = match (outcome_ready) {'
    '        TaskOutcome.Ready() => true,'
    '        TaskOutcome.Cancelled() => false,'
    '        TaskOutcome.Failed() => false'
    '    };'
) -join [char]10
$expected = $original.Replace('Task.LaunchResumable(activate, ', 'activate(').Replace('    let ready = await deadline.Join();', $projection)
$actual = Source 'crates/wang-core/tests/support/typed_unit_local_deadline_workers.wang.txt'
if ($actual -cne $expected -or (Digest $actual) -cne 'D7D1ACF6B250214454F2ED3739707BC1C985E540D74CD37D820832887E436D54' -or $actual.Contains('LaunchResumable') -or
    [regex]::Matches($actual, ' = activate\(').Count -ne 1 -or
    [regex]::Matches($actual, ' = await deadline;').Count -ne 1) {
    throw 'unexpected local deadline projection or source change'
}
Write-Output "local deadline: verified one local producer projection and one scoped child start; LF SHA-256 $(Digest $actual)"
