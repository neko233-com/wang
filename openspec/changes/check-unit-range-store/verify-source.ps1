#requires -Version 7.0
$ErrorActionPreference = 'Stop'
$root = (Resolve-Path -LiteralPath (Join-Path $PSScriptRoot '../../..')).Path
$before = @{
    accumulator = 'AC0FD5CABC436BABC7051B6A38BB77CA18C26E258A031D578B431682AF613F2D'
    loop_workers = 'EDC657F10AA0E8D647C50DABE917C512E3BDEE7CCB42B5A3322123FCE7865C04'
}
function Digest([string]$text) {
    [Convert]::ToHexString([Security.Cryptography.SHA256]::HashData([Text.Encoding]::UTF8.GetBytes($text)))
}
foreach ($case in @('accumulator','loop_workers')) {
    $count = 3
    $old = Join-Path $root "crates/wang-cli/tests/support/resumable_task_$case.wang"
    $new = Join-Path $root "crates/wang-core/tests/support/typed_unit_$case.wang.txt"
    $control = [IO.File]::ReadAllText($old).Replace([string][char]13,'')
    if ((Digest $control) -cne $before[$case]) { throw "review changed $case control first" }
    $expected = $control -creplace 'Task\.LaunchResumable\((tally|counted), ', '$1('
    $expected = $expected -creplace '(?m)^( +)let (\w+) = await (?:(\w+)\.(?:Join|Await)\(\)|Task\.Join\((\w+)\));$', {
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
        [regex]::Matches($actual,'let (?:tally_task|worker) = (?:tally|counted)\(').Count -ne 1 -or
        [regex]::Matches($actual,'TaskOutcome.Ready\(\)').Count -ne $count) {
        throw "unexpected $case source, effect order or projection"
    }
    Write-Output "$case verified $count projections and one direct start; LF SHA-256 $(Digest $actual)"
}
