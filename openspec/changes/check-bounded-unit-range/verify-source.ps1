#requires -Version 7.0
$ErrorActionPreference = 'Stop'
$root = (Resolve-Path -LiteralPath (Join-Path $PSScriptRoot '../../..')).Path
$before = @{
    counted_loop = 'DB75D5D140FDDAFF531D75E2A89A1C30E83F7568C3EEDAA0CFC0B25895DE5173'
    guarded_break = 'B6B3B99237133579A5EC8CF6FF37EC62668EE9D70033B32324929ED1D4CFD582'
}
function Digest([string]$text) {
    [Convert]::ToHexString([Security.Cryptography.SHA256]::HashData([Text.Encoding]::UTF8.GetBytes($text)))
}
foreach ($case in @('counted_loop','guarded_break')) {
    $count = 3
    $old = Join-Path $root "crates/wang-cli/tests/support/resumable_task_$case.wang"
    $new = Join-Path $root "crates/wang-core/tests/support/typed_unit_$case.wang.txt"
    $control = [IO.File]::ReadAllText($old).Replace([string][char]13,'')
    if ((Digest $control) -cne $before[$case]) { throw "review changed $case control first" }
    $expected = $control -creplace 'Task\.LaunchResumable\((counted|work), ', '$1('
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
        [regex]::Matches($actual,'let (?:task|worker) = (?:counted|work)\(').Count -ne 1 -or
        [regex]::Matches($actual,'TaskOutcome.Ready\(\)').Count -ne $count) {
        throw "unexpected $case source, effect order or projection"
    }
    Write-Output "$case verified $count projections and one direct start; LF SHA-256 $(Digest $actual)"
}
