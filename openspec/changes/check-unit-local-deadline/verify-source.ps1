#requires -Version 7.0
$ErrorActionPreference = 'Stop'
$root = (Resolve-Path -LiteralPath (Join-Path $PSScriptRoot '../../..')).Path
function Digest([string]$text) {
    [Convert]::ToHexString([Security.Cryptography.SHA256]::HashData([Text.Encoding]::UTF8.GetBytes($text)))
}
function Source([string]$path) {
    [IO.File]::ReadAllText((Join-Path $root $path)).Replace(([string][char]13 + [char]10), [string][char]10)
}
$original = Source 'crates/wang-cli/tests/support/resumable_local_deadline.wang'
if ((Digest $original) -cne '99638398C9AE168A4BCD1BBF629AAC3CA69A20118819723545A7B17C616AC544') {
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
$actual = Source 'crates/wang-core/tests/support/typed_unit_local_deadline.wang.txt'
if ($actual -cne $expected -or $actual.Contains('LaunchResumable') -or
    [regex]::Matches($actual, ' = activate\(').Count -ne 3 -or
    [regex]::Matches($actual, ' = await deadline;').Count -ne 1) {
    throw 'unexpected local deadline projection or source change'
}
Write-Output "local deadline: verified one local producer projection and three direct starts; LF SHA-256 $(Digest $actual)"
