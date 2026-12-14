#requires -Version 7.0
# Structural comparison only. This never starts a worker or a gate-waiting program.
$ErrorActionPreference = 'Stop'
Push-Location -LiteralPath (Join-Path $PSScriptRoot '../../..')
try {
    foreach ($name in 'workers','limit_drain','join','race') {
        $typed = [IO.File]::ReadAllText((Join-Path (Get-Location).Path "crates/wang-core/tests/support/typed_unit_$name.wang.txt")).Replace("`r","")
        $before = [IO.File]::ReadAllText((Join-Path (Get-Location).Path "crates/wang-cli/tests/support/resumable_task_$name.wang")).Replace("`r","")
        $canonical = $before -replace 'Task\.LaunchResumable\((\w+), ','$1(' -replace 'await (target\.(Join|Await)\(\)|Task\.Join\(target\))','await target'
        $reversed = $typed -replace 'let result = await target;\n    let (completed|ok) = match \(result\) \{\n        TaskOutcome\.Ready\(\) => true,\n        TaskOutcome\.Cancelled\(\) => false,\n        TaskOutcome\.Failed\(\) => false\n    \};','let $1 = await target;'
        if ($reversed -cne $canonical){throw "source mismatch $name"}
        Write-Output ('verified ' + $name + ': ' + [regex]::Matches($before,'Task\.LaunchResumable\(').Count + ' direct starts / ' + [regex]::Matches($typed,'await target;').Count + ' awaits')
    }
} finally {
    Pop-Location
}
