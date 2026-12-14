#requires -Version 7.0
# Read-only. Do not start these sources here: one waits on external gates.
$ErrorActionPreference = 'Stop'
$root = (Resolve-Path -LiteralPath (Join-Path $PSScriptRoot '../../..')).Path
$controls = [ordered]@{
    chain = @(3, 6, 'BB412B3238FE36E2EC4838F4F9F8FE77BCCF19D3CE99BEBA87A0663C34BFC06A')
    chain_workers = @(1, 3, '77816825C194816D1C1BA7A43A221C283D2F2ED28763BCC6F559EA04F7096108')
}
$start = [regex]'Task\.LaunchResumable\((?<worker>\w+), '
$wait = [regex]'(?m)^    let (?<local>\w+) = await (?:(?<target>\w+)\.(?:Join|Await)\(\)|Task\.Join\((?<target>\w+)\));$'
foreach ($name in $controls.Keys) {
    $src = [IO.File]::ReadAllText((Join-Path $root "crates/wang-cli/tests/support/resumable_task_$name.wang")).Replace("`r", "")
    $digest = [Convert]::ToHexString([Security.Cryptography.SHA256]::HashData([Text.Encoding]::UTF8.GetBytes($src)))
    $starts, $waits, $before = $controls[$name]
    if ($digest -cne $before -or $start.Matches($src).Count -ne $starts -or $wait.Matches($src).Count -ne $waits) {
        throw "Review changed group B source: $name"
    }
    $expected = $start.Replace($src, '${worker}(')
    $expected = $wait.Replace($expected, {
        param($m)
        $target = $m.Groups['target'].Value
        $local = $m.Groups['local'].Value
        $lines = @(
            "    let outcome_$local = await $target;"
            "    let $local = match (outcome_$local) {"
            '        TaskOutcome.Ready() => true,'
            '        TaskOutcome.Cancelled() => false,'
            '        TaskOutcome.Failed() => false'
            '    };'
        )
        return $lines -join "`n"
    })
    $path = Join-Path $root "crates/wang-core/tests/support/typed_unit_$name.wang.txt"
    $migrated = [IO.File]::ReadAllText($path).Replace("`r", "")
    if ($expected -cne $migrated -or $migrated -match 'LaunchResumable|await [^;]+\(') {
        throw "Migration changed more than direct launch and terminal projection: $name"
    }
    Write-Output ("verified B2 {0}: {1} starts, {2} waits" -f $name, $starts, $waits)
}
