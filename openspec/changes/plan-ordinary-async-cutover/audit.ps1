#requires -Version 7.0
# Source snapshot only. Never starts Wang or a gate-waiting fixture.
$ErrorActionPreference = 'Stop'
$root = (Resolve-Path -LiteralPath (Join-Path $PSScriptRoot '../../..')).Path
$doc = [IO.File]::ReadAllText((Join-Path $root 'docs/ordinary-async-cutover.md'))
$ledger = @{}
foreach ($m in [regex]::Matches($doc, '(?m)^\| [A-F] \| `([a-z_]+)` \| `([^`]+)` \| (\d+/\d+) \|')) {
    $ledger.Add($m.Groups[1].Value, "$($m.Groups[2].Value) $($m.Groups[3].Value)")
}
if ($ledger.Count -ne 29) { throw 'Expected 29 continuation rows in the migration ledger' }
$fixtureFor = [Collections.Generic.Dictionary[string,string]]::new([StringComparer]::Ordinal)
foreach ($id in $ledger.Keys) {
    $leaf = ($id.Split('_') | ForEach-Object { $_.Substring(0,1).ToUpperInvariant() + $_.Substring(1) }) -join ''
    $fixtureFor.Add("crates/wang-cli/tests/support/$leaf.wang", $id)
}

# This scanner is intentionally limited to the checked-in one-line launch
# shapes. Review new syntax (especially interpolation) before changing counts.
$sync = @{ 'examples/Async.wang' = '4/3'; 'tests/typed-task-await.test.wang' = '2/5' }
$t = @{ workers = 0; starts = 0; instance = 0; alias = 0; static = 0; selectors = 0;
        main = 0; resumed = 0; bound = 0; sent = 0; dropped = 0 }
Push-Location -LiteralPath $root
try {
    $sources = @(rg --no-config -l -g '*.wang' -- '\basync\s+fn\b|\bawait\b|Task\.LaunchResumable' .)
    if ($LASTEXITCODE -ne 0) { throw 'Expected rg and a populated Wang source checkout' }
    foreach ($path in $sources) {
        $file = ($path.Replace('\','/') -replace '^\./','')
        $source = [IO.File]::ReadAllText((Join-Path $root $file))
        $code = $source -replace '(?s:/\*.*?\*/)|//[^\r\n]*|"(?:[^"\\]|\\.)*"', ' '
        $workers = @([regex]::Matches($code, '\basync\s+fn\s+(\w+)') | ForEach-Object { $_.Groups[1].Value })
        $waits = [regex]::Matches($code, '\bawait\b').Count
        $starts = [regex]::Matches($code, '\bTask\.LaunchResumable\b').Count
        if ($workers.Count + $waits + $starts -eq 0) { continue }
        if ($sync.ContainsKey($file)) {
            if ($starts -or "$($workers.Count)/$waits" -ne $sync[$file]) { throw "Sync census changed: $file" }
            $sync.Remove($file)
            continue
        }
        $stem = ''
        if (!$fixtureFor.TryGetValue($file, [ref]$stem) -or !$ledger.ContainsKey($stem)) {
            throw "Unlisted async caller: $file"
        }
        $caller = ''
        $routes = [ordered]@{}
        $seen = @{}
        $count = 0
        foreach ($line in ($code -split '\r?\n')) {
            if ($line -match '^\s*(?:async\s+)?fn\s+(\w+)\(') { $caller = $Matches[1] }
            if ($line -notmatch '\bTask\.LaunchResumable\(\s*(\w+)') { continue }
            $worker = $Matches[1]
            if (!$caller -or $worker -cnotin $workers) { throw "Unresolved start: $file $line" }
            $seen[$worker] = $true
            $route = "$caller>$worker"
            $routes[$route] = 1 + $routes[$route]
            $count++
            if ($caller -ceq 'main') { $t.main++ }
            if ($caller -cin $workers) { $t.resumed++ }
            if ($line -match '^\s*let\s+\w+\s*=\s*Task\.LaunchResumable') { $t.bound++ }
            elseif ($line -match '^\s*\w+\.Send\(Task\.LaunchResumable') { $t.sent++ }
            elseif ($line -match '^\s*Task\.LaunchResumable') { $t.dropped++ }
            else { throw "Review new launch form: $file $line" }
        }
        $str = ($routes.GetEnumerator() | ForEach-Object {
            if ($_.Value -gt 1) { "$($_.Key)*$($_.Value)" } else { $_.Key }
        }) -join ', '
        if ($seen.Count -ne $workers.Count -or $count -ne $starts -or "$str $starts/$waits" -cne $ledger[$stem]) {
            throw "Review $file : $str $starts/$waits"
        }
        $ledger.Remove($stem)
        $t.workers += $workers.Count
        $t.starts += $starts
        $t.instance += [regex]::Matches($code, '\bawait\s+(?!Task\.)\w+\.Join\(\)').Count
        $t.alias += [regex]::Matches($code, '\bawait\s+\w+\.Await\(\)').Count
        $t.static += [regex]::Matches($code, '\bawait\s+Task\.Join\(').Count
        $t.selectors += [regex]::Matches($code, '\bawait\s+Task\.Join\(match\b').Count
    }
} finally {
    Pop-Location
}
if ($ledger.Count -or $sync.Count) { throw 'One or more listed fixtures were not found' }
$expected = @{ workers = 42; starts = 57; instance = 92; alias = 7; static = 10; selectors = 2;
               main = 40; resumed = 2; bound = 45; sent = 4; dropped = 8 }
foreach ($name in $expected.Keys) {
    if ($t[$name] -ne $expected[$name]) { throw "Review $name : $($t[$name])" }
}
'Source inventory matches: 29 continuation files, 42 workers, 57 starts, 109 waits; 2 sync files, 6 declarations, 8 prefixes.'
