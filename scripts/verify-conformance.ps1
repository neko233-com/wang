#requires -Version 7.2
param(
    [string]$Wang = (Join-Path $PSScriptRoot '../target/release/wang.exe'),
    [ValidateRange(2,256)][int]$Jobs = 8,
    [ValidateRange(1,50)][int]$Repeat = 1,
    [switch]$VmOnly
)
$ErrorActionPreference = 'Stop'
$Wang = (Resolve-Path -LiteralPath $Wang).Path
& "$PSScriptRoot/generate-conformance.ps1" -Check
$root = Join-Path $PSScriptRoot '../tests/conformance' -Resolve
$expected = [Collections.Generic.Dictionary[string,string]]::new([StringComparer]::Ordinal)
$groups = [Collections.Generic.List[string]]::new()
foreach ($file in Get-ChildItem $root -Recurse -File -Filter '*.test.wang') {
    $relative = [IO.Path]::GetRelativePath($root, $file.FullName).Replace('\','/')
    $groups.Add($relative.Substring(0, $relative.Length - '.test.wang'.Length))
    foreach ($line in [IO.File]::ReadLines($file.FullName)) {
        if ($line -cmatch '^@test fn (\w+)\(') { $expected.Add($Matches[1], $relative) }
    }
}
if ($expected.Count -le 50000) { throw 'Expected >50000 distinct cases' }
$listed = @(& $Wang test $root --list-groups)
if ($LASTEXITCODE -or (Compare-Object $listed $groups -CaseSensitive)) { throw 'Group discovery mismatch' }

# Time only the CLI, not generation or comparison. Capture every terminal status.
$modes = @('vm')
if (!$VmOnly) { $modes += 'native' }
foreach ($mode in $modes) {
    foreach ($n in 1,$Jobs) {
        $params = @('test', $root, '--strict', '-j', $n, '-v')
        if ($mode -eq 'native') { $params += '--native' }
        for ($i = 1; $i -le $Repeat; $i++) {
            $watch = [Diagnostics.Stopwatch]::StartNew()
            $lines = & $Wang @params
            $watch.Stop()
            if ($LASTEXITCODE) { throw "$mode -j $n failed: $($lines | Select-Object -Last 10)" }
            $seen = [Collections.Generic.HashSet[string]]::new([StringComparer]::Ordinal)
            $current = ''
            foreach ($line in $lines) {
                if ($line -cmatch '^== (.+) ==$') {
                    $current = $Matches[1].Replace('\','/')
                    if ($mode -eq 'native') { $current = [IO.Path]::GetRelativePath($root,$current).Replace('\','/') }
                } elseif ($line -cmatch '^test (?:.+::)?(\w+) \.\.\. ok(?: \(\d+ ms\))?$') {
                    $id = $Matches[1]
                    if (!$seen.Add($id) -or $expected[$id] -cne $current) { throw "Unexpected or duplicate: $current / $id" }
                }
            }
            if ($seen.Count -ne $expected.Count) {
                $missing = $expected.Keys | Where-Object { !$seen.Contains($_) } | Select-Object -First 5
                throw "Missing tests: $missing"
            }
            "$mode -j $n run $i : $($seen.Count) passed in $($watch.ElapsedMilliseconds) ms"
        }
    }
}
