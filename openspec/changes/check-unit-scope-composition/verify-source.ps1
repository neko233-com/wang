#requires -Version 7.2
# This is a source audit only. It cannot establish scheduler drain or CLI parity.
$ErrorActionPreference = 'Stop'
$root = (Resolve-Path -LiteralPath (Join-Path $PSScriptRoot '../../..')).Path
function Read-Lf([string]$file) {
    [IO.File]::ReadAllText((Join-Path $root $file)).Replace("`r`n", "`n")
}
function Hash-Lf([string]$text) {
    [Convert]::ToHexString([Security.Cryptography.SHA256]::HashData([Text.Encoding]::UTF8.GetBytes($text)))
}

$original = Read-Lf 'crates/wang-cli/tests/support/resumable_task_scope.wang'
if ((Hash-Lf $original) -cne '818A6EB8C29616C0B39BBB6D883F43CD2E0247C3A849763759D14047EA4DA77C') {
    throw 'Review the changed scope control before migrating it.'
}
$prefix = 'crates/wang-core/tests/support/typed_unit_'
$typed = Read-Lf ($prefix + 'scope.wang.txt')

# Preserve every other byte of the original, including all three mode calls,
# the still-linked ordinary sibling, the parent round trip and the bare root launch.
$expected = $original -creplace 'Task\.LaunchResumable\(([a-z_]+), ', '$1('
$expected = $expected.Replace('let b = await ancestor.Await();', 'let b = ancestor.Join();')
$expected = [regex]::Replace($expected, '(?m)^    let (\w+) = await (\w+)\.Join\(\);$', {
    param($line)
    $name = $line.Groups[1].Value
    $operand = $line.Groups[2].Value
    @(
        "    let outcome_$name = await $operand;"
        "    let $name = match (outcome_$name) {"
        '        TaskOutcome.Ready() => true,'
        '        TaskOutcome.Cancelled() => false,'
        '        TaskOutcome.Failed() => false'
        '    };'
    ) -join "`n"
})
if (!$typed.Equals($expected, [StringComparison]::Ordinal) -or
    $typed -cmatch 'LaunchResumable|await ancestor' -or
    [regex]::Matches($typed, '(?m)^    let outcome_\w+ = await \w+;$').Count -ne 6) {
    throw 'Full scope differs outside the six direct starts, six Unit projections or explicit owner Join.'
}

# Independently compare the four isolated observations. Their ordinary helpers
# may be shared only verbatim. No helper is allowed to replace the main suffix.
$mains = foreach ($slice in 'exercise_scope', 'scope_failure', 'scope_ancestor', 'scope_drain') {
    $source = Read-Lf ($prefix + $slice + '.wang.txt')
    $entry = [regex]::Match($source, '(?ms)^fn main\(\) \{\n(.*)\n\}\n\z')
    if (!$entry.Success) { throw "Missing main in $slice" }
    foreach ($decl in [regex]::Split($source.Substring(0, $entry.Index), '(?m)(?=^(?:async )?fn )')) {
        if ($decl.Length -gt 0 -and !$typed.Contains($decl, [StringComparison]::Ordinal)) {
            throw "A declaration from $slice differs in the full scope."
        }
    }
    $entry.Groups[1].Value
}
$main = "fn main() {`n" + ($mains[0..2] -join "`n") + "`n`n" + $mains[3] + "`n}`n"
if (!$typed.EndsWith($main, [StringComparison]::Ordinal)) {
    throw 'Expected mode calls, failure, ancestor and the original unjoined drain inside main.'
}
Write-Output "Verified full scope source composition only; LF SHA-256 $(Hash-Lf $typed)"
