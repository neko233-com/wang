#requires -Version 7.0
$ErrorActionPreference = 'Stop'
$root = (Resolve-Path -LiteralPath (Join-Path $PSScriptRoot '../../..')).Path
$before = @{
    task_after_ms = '89288AC7511A7E0ECD661277F8ABA9EB63D6A216092E7335A864C9FCD2A12DCF'
    task_after_ms_dynamic = '165A226E04698ACBA0D861828A4B17301274943AD68C30C0BE3FA3025CE84445'
}
function Digest([string]$text) {
    [Convert]::ToHexString([Security.Cryptography.SHA256]::HashData([Text.Encoding]::UTF8.GetBytes($text)))
}
foreach ($case in @('task_after_ms','task_after_ms_dynamic')) {
    $old = Join-Path $root "crates/wang-cli/tests/support/$case.wang"
    $new = Join-Path $root "crates/wang-core/tests/support/typed_unit_$case.wang.txt"
    $control = [IO.File]::ReadAllText($old).Replace([string][char]13,'')
    if ((Digest $control) -cne $before[$case]) { throw "review changed $case control first" }
    $dynamic = $case -ceq 'task_after_ms_dynamic'
    $starts = if ($dynamic) { 1 } else { 3 }
    $sites = if ($dynamic) { 1 } else { 2 }
    if ([regex]::Matches($control,'Task\.LaunchResumable\(').Count -ne $starts) {
        throw "unexpected $case start count"
    }
    $expected = $control -creplace 'Task\.LaunchResumable\((deadline_success|deadline_cancelled|observe_failure), ', '$1('
    $expected = $expected -creplace '(?m)^( +)let (\w+) = await (?:(\w+)\.Join\(\)|Task\.Join\((\w+)\));$', {
        $indent = $_.Groups[1].Value
        $binding = $_.Groups[2].Value
        $operand = $_.Groups[3].Value + $_.Groups[4].Value
        # In this frozen control only the explicit cancellation observer
        # uses static Task.Join. The helpers assert !success and !ok.
        $failed = if ($_.Groups[4].Success) { 'true' } else { 'false' }
        $cancelled = if ($dynamic) { 'true' } else { 'false' }
        @(
            "$indent" + "let outcome_$binding = await $operand;"
            "$indent" + "let $binding = match (outcome_$binding) {"
            "$indent    TaskOutcome.Ready() => true,"
            "$indent    TaskOutcome.Cancelled() => $cancelled,"
            "$indent    TaskOutcome.Failed() => $failed"
            "$indent};"
        ) -join [char]10
    }
    $actual = [IO.File]::ReadAllText($new).Replace([string][char]13,'')
    if ($actual -cne $expected -or $actual.Contains('LaunchResumable') -or
        [regex]::Matches($actual,'TaskOutcome\.Ready\(\)').Count -ne $sites) {
        throw "unexpected $case source, effect order or projection"
    }
    Write-Output "$case verified $sites terminal projections and $starts direct starts; LF SHA-256 $(Digest $actual)"
}
