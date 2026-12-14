#requires -Version 7.0
# Only the launch and await change. No extra joins, sleeps or channel operations.
$ErrorActionPreference = 'Stop'
$root = (Resolve-Path -LiteralPath (Join-Path $PSScriptRoot '../../..')).Path
$before = Join-Path $root 'crates/wang-cli/tests/support/resumable_task_scope.wang'
$after = Join-Path $root 'crates/wang-core/tests/support/typed_unit_exercise_scope.wang.txt'
$source = [IO.File]::ReadAllText($before).Replace("`r", "")
$digest = [Convert]::ToHexString([Security.Cryptography.SHA256]::HashData([Text.Encoding]::UTF8.GetBytes($source)))
if ($digest -cne '818A6EB8C29616C0B39BBB6D883F43CD2E0247C3A849763759D14047EA4DA77C') {
    throw 'Review the changed scope control before migrating it.'
}
# Keep the original first subsection and its exact three invocations only.
$scope = $source.Substring(0, $source.IndexOf('async fn nested_panic(')).Replace("fn empty() {}`n`n", "")
$main = $source.Substring($source.IndexOf('fn main() {'))
$expected = $scope + $main.Substring(0, $main.IndexOf('    exercise_failure();')) + "}`n"
$expected = $expected.Replace('Task.LaunchResumable(suspended, target, owner, out)', 'suspended(target, owner, out)')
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
    throw 'Invalid C2 source migration'
}
Write-Output 'verified C2 exercise_scope: 3 modes, 2 exclusive launch sites, 1 bound observer, 1 wait'
