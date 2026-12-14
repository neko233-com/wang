#requires -Version 7.0
$ErrorActionPreference = 'Stop'
$root = (Resolve-Path -LiteralPath (Join-Path $PSScriptRoot '../../..')).Path
$before = @{
    branch = 'FF232272C1569D5006C243F4C5BFD936FADBC83BF82F2614A64D66BC02E4B22C'
    branch_workers = '118E7622D1FB17A130478A514E3C836CFD906A90CC259B25A2FEBBFAFFD8209E'
}
function Digest([string]$text) {
    [Convert]::ToHexString([Security.Cryptography.SHA256]::HashData([Text.Encoding]::UTF8.GetBytes($text)))
}
foreach ($case in @('branch','branch_workers')) {
    $old = Join-Path $root "crates/wang-cli/tests/support/resumable_task_$case.wang"
    $new = Join-Path $root "crates/wang-core/tests/support/typed_unit_$case.wang.txt"
    $control = [IO.File]::ReadAllText($old).Replace([string][char]13,'')
    if ((Digest $control) -cne $before[$case]) { throw "review changed $case control first" }
    $expected = $control -creplace 'Task\.LaunchResumable\((run|branch), ', '$1('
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
        [regex]::Matches($actual,'TaskOutcome.Ready\(\)').Count -ne 4) {
        throw "unexpected $case source, effect order or projection"
    }
    Write-Output "$case verified four projections and one direct start; LF SHA-256 $(Digest $actual)"
}
