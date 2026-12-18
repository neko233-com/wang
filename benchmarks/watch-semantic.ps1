# Opt-in Windows measurement using an existing Wang CLI; no Go, SDK, or network.
[CmdletBinding()]
param(
    [Parameter(Mandatory)][string]$Wang,
    [ValidateRange(20, 100)][int]$Samples = 25,
    [ValidateRange(1, 10)][int]$Warmup = 3,
    [ValidateSet('default', 'enabled', 'disabled')][string]$BodyReplay = 'default'
)

$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest
if (-not $IsWindows) { throw 'This benchmark is scoped to Windows.' }
$compiler = (Resolve-Path -LiteralPath $Wang).Path
if (-not [IO.File]::Exists($compiler)) { throw 'Wang must be an existing executable file.' }
$run = [IO.Directory]::CreateTempSubdirectory('wang-watch-semantic-').FullName
$root = [IO.Directory]::CreateDirectory((Join-Path $run 'fixture')).FullName
$wangHome = [IO.Directory]::CreateDirectory((Join-Path $run 'wang-home')).FullName
$utf8 = [Text.UTF8Encoding]::new($false)
$nl = [string][char]10
$timeoutMs = 15000
$editPath = Join-Path $root 'Mod50.wang'
$pendingPath = Join-Path $root '.new-module'
$seedReturn = 'return (a + b) as int64;'
$stopOffset = 9999

function Start-Wang([string[]]$Arguments) {
    $info = [Diagnostics.ProcessStartInfo]::new($compiler)
    $info.WorkingDirectory = $root
    $info.UseShellExecute = $false
    $info.CreateNoWindow = $true
    $info.RedirectStandardOutput = $true
    $info.RedirectStandardError = $true
    $info.Environment['WANG_HOME'] = $wangHome
    $info.Environment['WANG_WATCH_STATS'] = '1'
    switch ($BodyReplay) {
        'enabled' { $info.Environment['WANG_WATCH_BODY_REUSE'] = '1' }
        'disabled' { $info.Environment['WANG_WATCH_BODY_REUSE'] = '0' }
        default { [void]$info.Environment.Remove('WANG_WATCH_BODY_REUSE') }
    }
    foreach ($arg in $Arguments) { $info.ArgumentList.Add($arg) }
    return [Diagnostics.Process]::Start($info)
}

function Close-Wang([Diagnostics.Process]$Process) {
    try {
        if (-not $Process.HasExited) { $Process.Kill() }
        if (-not $Process.WaitForExit(3000)) { throw 'Owned Wang process did not exit after cleanup.' }
    } finally { $Process.Dispose() }
}

function Invoke-Fresh([string[]]$Arguments) {
    $clock = [Diagnostics.Stopwatch]::StartNew()
    $process = Start-Wang $Arguments
    try {
        $out = $process.StandardOutput.ReadToEndAsync()
        $err = $process.StandardError.ReadToEndAsync()
        if (-not $process.WaitForExit($timeoutMs)) { throw "Fresh Wang timed out: $Arguments" }
        return @{
            Exit = $process.ExitCode
            Out = ($out.GetAwaiter().GetResult() -replace '\r\n', $nl).TrimEnd([char]10)
            Err = $err.GetAwaiter().GetResult()
            Ms = [Math]::Round($clock.Elapsed.TotalMilliseconds, 3)
        }
    } finally { Close-Wang $process }
}

function Receive-Line($Stream, [Diagnostics.Stopwatch]$Clock, [string]$Context) {
    if ($null -eq $Stream.Pending) { $Stream.Pending = $Stream.Reader.ReadLineAsync() }
    $remaining = $timeoutMs - $Clock.Elapsed.TotalMilliseconds
    if ($remaining -le 0) { throw "Watch timed out: $Context" }
    $line = $Stream.Pending.WaitAsync([TimeSpan]::FromMilliseconds($remaining)).GetAwaiter().GetResult()
    $Stream.Pending = $null
    if ($null -eq $line) { throw "Watch exited before $Context" }
    return $line
}

function Expect-Line($Stream, [Diagnostics.Stopwatch]$Clock, [string]$Expected) {
    $line = Receive-Line $Stream $Clock $Expected
    if ($line -cne $Expected) { throw "Expected '$Expected'; got '$line'." }
}

function Replace-Once([string]$Source, [string]$Needle, [string]$Replacement) {
    $first = $Source.IndexOf($Needle, [StringComparison]::Ordinal)
    if ($first -lt 0 -or $first -ne $Source.LastIndexOf($Needle, [StringComparison]::Ordinal)) {
        throw "m50 source seed changed: expected one '$Needle'."
    }
    return $Source.Replace($Needle, $Replacement)
}

function Set-Leaf([string]$Return) {
    $updated = Replace-Once $leaf $seedReturn $Return
    [IO.File]::WriteAllText($pendingPath, $updated, $utf8)
    $clock = [Diagnostics.Stopwatch]::StartNew()
    [IO.File]::Move($pendingPath, $editPath, $true)
    return $clock
}

function Observe-Bodies([Diagnostics.Stopwatch]$Clock, [string]$Phase, [int]$Total, [int]$ExpectedReplay) {
    if ($BodyReplay -eq 'default') { return }
    $phaseName = [regex]::Escape($Phase)
    $line = Receive-Line $watchErr $Clock "body checking telemetry ($Phase)"
    $body = [regex]::Match($line, "^\[wang\] source-watch bodies phase=$phaseName checked=(\d+) replayed=(\d+) elapsed_us=(\d+)$")
    if (-not $body.Success) { throw "Missing body checks: $line" }
    $checked = [int]$body.Groups[1].Value
    $replayed = [int]$body.Groups[2].Value
    if ($checked + $replayed -ne $Total -or ($ExpectedReplay -ge 0 -and $replayed -ne $ExpectedReplay)) {
        throw "Unexpected body checking for $Phase (expected total $Total and replay $ExpectedReplay): $line"
    }
    return @{ checked = $checked; replayed = $replayed; elapsed_us = [long]$body.Groups[3].Value }
}

function Observe-Reload([int]$Offset, [int]$Visit, [bool]$Reuse = $false) {
    $clock = Set-Leaf "return (a + b + $Offset) as int64;"
    Expect-Line $watchErr $clock '[wang] source-watch syntax phase=reload hits=50 misses=1 checked=true'
    $hits = [int]$Reuse
    $checks = 1 - $hits
    Expect-Line $watchErr $clock "[wang] source-watch semantic phase=reload hits=$hits checks=$checks checked=true"
    # 49 clean leaf files with 8 closed bodies each; declarations and all
    # other function bodies still follow the normal checked build.
    $expectedReplay = if ($BodyReplay -eq 'enabled' -and -not $Reuse) { 392 } else { 0 }
    $bodies = Observe-Bodies $clock 'reload' (501 * $checks) $expectedReplay
    $publication = Receive-Line $watchErr $clock 'checked publication'
    $editToPublication = [Math]::Round($clock.Elapsed.TotalMilliseconds, 3)
    $timing = [regex]::Match($publication, '^\[wang\] published new program \(51 module\(s\)\) in (\d+) ms$')
    if (-not $timing.Success) { throw "Missing checked publication: $publication" }
    $expected = "total=$(2550 + $Offset) modules=50"
    Expect-Line $watchOut $clock $expected
    Expect-Line $watchOut $clock "visit=$Visit"
    $result = [ordered]@{
        offset = $Offset; expected_line = $expected; visit = $Visit
        syntax_hits = 50; syntax_misses = 1; semantic_hits = $hits; actual_checks = $checks
        build_to_publication_ms = [long]$timing.Groups[1].Value
        edit_to_observed_publication_ms = $editToPublication
    }
    if ($null -ne $bodies) {
        $result.bodies_checked = $bodies.checked
        $result.bodies_replayed = $bodies.replayed
        $result.body_phase_elapsed_us = $bodies.elapsed_us
    }
    return $result
}

function Observe-Sample([int]$Offset, [int]$Visit) {
    $sample = Observe-Reload $Offset $Visit
    $fresh = Invoke-Fresh @('run', '.')
    if ($fresh.Exit -ne 0 -or $fresh.Out -cne $sample.expected_line) {
        throw "Fresh process did not match the applied build: $($fresh.Out) $($fresh.Err)"
    }
    $sample.fresh_process_wall_ms = $fresh.Ms
    $sample
}

function Get-Ranks($Rows, [string]$Property) {
    $sorted = @($Rows | ForEach-Object { [double]$_[$Property] } | Sort-Object)
    return [ordered]@{
        p50 = $sorted[([int][Math]::Ceiling(.50 * $sorted.Count)) - 1]
        p95 = $sorted[([int][Math]::Ceiling(.95 * $sorted.Count)) - 1]
    }
}

function Digest([string]$Content) {
    return [Convert]::ToHexString([Security.Cryptography.SHA256]::HashData($utf8.GetBytes($Content)))
}

$seed = Join-Path $PSScriptRoot 'projects/m50'
$files = @(Get-ChildItem -LiteralPath $seed -File -Filter '*.wang' | Sort-Object Name)
if ($files.Count -ne 51) { throw 'Expected the m50 seed with an entry and 50 leaves.' }
$padding = [Text.StringBuilder]::new()
foreach ($index in 1..8) {
    [void]$padding.Append("fn bench_workload_$index(seed: int) -> int {$nl    var value = seed;$nl")
    foreach ($n in 1..12) { [void]$padding.Append("    value = (value + $n) * 2 - $n;$nl") }
    [void]$padding.Append("    return value;$nl}$nl")
}
$seedIdentity = [Text.StringBuilder]::new()
$fixtureIdentity = [Text.StringBuilder]::new()
$lineCount = 0
$byteCount = 0L
$leaf = $null
foreach ($sourceFile in $files) {
    $source = [IO.File]::ReadAllText($sourceFile.FullName).Replace(([string][char]13 + $nl), $nl)
    [void]$seedIdentity.Append("$($sourceFile.Name)$nl$source$nl")
    if ($sourceFile.Name -ceq 'Main.wang') {
        $source = Replace-Once $source 'fn main() {' "hot var visits: int = 0;$nl fn main(args: [string]) {"
        $output = '    Io.Println("total={total} modules=50");'
        $keepAlive = @(
            $output, '    if (args.Len() == 1) {', '        visits += 1;', '        Io.Println("visit={visits}");',
            "        if (total != $(2550 + $stopOffset)) {", '            while (true) { Time.SleepMs(20); }', '        }', '    }'
        ) -join $nl
        $source = Replace-Once $source $output $keepAlive
    } else {
        $source += $nl + $padding.ToString()
    }
    if ($sourceFile.Name -ceq 'Mod50.wang') {
        $leaf = $source
        $source = Replace-Once $source $seedReturn 'return (a + b + 1000) as int64;'
    }
    [void]$fixtureIdentity.Append("$($sourceFile.Name)$nl$source$nl")
    $lineCount += ($source -split $nl).Count - [int]$source.EndsWith($nl)
    $byteCount += $utf8.GetByteCount($source)
    [IO.File]::WriteAllText((Join-Path $root $sourceFile.Name), $source, $utf8)
}
if ($null -eq $leaf) { throw 'The m50 edit target is missing.' }
$manifest = @('[package]', 'name = "wang-watch-semantic-bench"', 'entry = "Main.wang"', '') -join $nl
[IO.File]::WriteAllText((Join-Path $root 'wang.toml'), $manifest, $utf8)
[IO.File]::WriteAllText((Join-Path $root 'wang.lock'), "version = 1$nl", $utf8)
[void]$fixtureIdentity.Append("wang.toml$nl$manifest$nl")
[void]$fixtureIdentity.Append("wang.lock$nl" + "version = 1$nl$nl")

$version = Invoke-Fresh @('version')
if ($version.Exit -ne 0) { throw "Wang version failed: $($version.Err)" }
$watch = Start-Wang @('run', '.', '--watch', '--', 'hold')
try {
    $watchOut = @{ Reader = $watch.StandardOutput; Pending = $null }
    $watchErr = @{ Reader = $watch.StandardError; Pending = $null }
    $startup = [Diagnostics.Stopwatch]::StartNew()
    Expect-Line $watchErr $startup '[wang] source-watch syntax phase=initial hits=0 misses=51 checked=true'
    Expect-Line $watchErr $startup '[wang] source-watch semantic phase=initial hits=0 checks=1 checked=true'
    $null = Observe-Bodies $startup 'initial' 501 0
    Expect-Line $watchErr $startup '[wang] watching 53 file(s); press Ctrl+C to stop'
    Expect-Line $watchOut $startup 'total=3550 modules=50'
    Expect-Line $watchOut $startup 'visit=1'

    $warmupRows = @(foreach ($i in 1..$Warmup) { Observe-Sample (1000 + $i) (1 + $i) })
    $rows = @(foreach ($i in 1..$Samples) { Observe-Sample (1000 + $Warmup + $i) (1 + $Warmup + $i) })
    if ($rows.Count -ne $Samples) { throw 'Wrong measured sample count.' }

    $bad = Set-Leaf 'return "not an integer";'
    $warmError = Receive-Line $watchErr $bad 'semantic error diagnostic'
    if ($warmError -notmatch '^error:.*(return|int64)') { throw "Missing checked type error: $warmError" }
    for ($i = 0; ; $i++) {
        if ($i -ge 64) { throw 'Unbounded rejected-edit diagnostics.' }
        $line = Receive-Line $watchErr $bad 'rejected syntax telemetry'
        if ($line -ceq '[wang] source-watch syntax phase=reload hits=50 misses=1 checked=false') { break }
        if ($line -match 'published new program') { throw 'Invalid program was published.' }
    }
    Expect-Line $watchErr $bad '[wang] source-watch semantic phase=reload hits=0 checks=1 checked=false'
    $null = Observe-Bodies $bad 'reload' 501 -1
    $coldBad = Invoke-Fresh @('run', '.')
    if ($coldBad.Exit -eq 0 -or $coldBad.Out -or -not $coldBad.Err.Contains($warmError)) {
        throw "Cold rejection differs from warm rejection: $($coldBad.Err)"
    }

    # Restore the previous checked bytes; a rejected edit did not restart main.
    $restored = Observe-Reload $rows[-1].offset ($rows[-1].visit + 1) $true
    $before = [IO.File]::GetLastWriteTimeUtc($editPath)
    $hashBefore = (Get-FileHash -LiteralPath $editPath).Hash
    [IO.File]::SetLastWriteTimeUtc($editPath, $before.AddMinutes(-1))
    if ([IO.File]::GetLastWriteTimeUtc($editPath) -eq $before -or (Get-FileHash -LiteralPath $editPath).Hash -ne $hashBefore) {
        throw 'Metadata-only control did not preserve bytes and change mtime.'
    }
    $watchErr.Pending = $watchErr.Reader.ReadLineAsync()
    $watchOut.Pending = $watchOut.Reader.ReadLineAsync()
    Start-Sleep -Milliseconds 700
    if ($watchErr.Pending.IsCompleted -or $watchOut.Pending.IsCompleted) { throw 'Touch-only control caused output or watch exited.' }

    # Exit normally on an ordinary valid source edit. Failures use the finally
    # block to terminate only the owned process and bound the wait.
    $null = Observe-Reload $stopOffset ($restored.visit + 1)
    if (-not $watch.WaitForExit($timeoutMs) -or $watch.ExitCode -ne 0) {
        throw 'Watch did not exit normally after the ending edit.'
    }
} finally { Close-Wang $watch }

$receipt = [ordered]@{
    schema = 'wang-watch-semantic-benchmark/2'; observed_utc = [DateTime]::UtcNow.ToString('o')
    host = [ordered]@{
        os = [Environment]::OSVersion.VersionString
        architecture = [Runtime.InteropServices.RuntimeInformation]::OSArchitecture.ToString()
        logical_processors = [Environment]::ProcessorCount
        powershell = $PSVersionTable.PSVersion.ToString()
    }
    compiler = [ordered]@{ version = $version.Out; sha256 = (Get-FileHash -LiteralPath $compiler).Hash }
    fixture = [ordered]@{
        version = 'm50-semantic-v1'; seed = 'benchmarks/projects/m50'
        seed_sha256 = Digest $seedIdentity.ToString()
        project_sha256 = Digest $fixtureIdentity.ToString()
        source_files = 51; source_lines = $lineCount; source_bytes = $byteCount
        checked_padding_functions_per_leaf = 8; assignments_per_padding_function = 12
        edited_source_file = 'Mod50.wang'
    }
    measurement = [ordered]@{
        clocks = [ordered]@{
            build_to_publication_ms = 'integer ms inside Wang from detected edit to checked publication log'
            edit_to_observed_publication_ms = 'wall ms immediately before atomic replace through reading the publication line'
            fresh_process_wall_ms = 'wall ms for fresh Wang process running the same edit; not cold filesystem'
        }
        percentile = 'nearest rank: sorted[ceil(p*n)-1]'; default_watch_poll_ms = 200
        warmup_count = $Warmup; measured_count = $Samples; body_replay = $BodyReplay
    }
    p50_p95_ms = [ordered]@{
        build_to_publication = Get-Ranks $rows 'build_to_publication_ms'
        edit_to_observed_publication = Get-Ranks $rows 'edit_to_observed_publication_ms'
        fresh_process_wall = Get-Ranks $rows 'fresh_process_wall_ms'
    }
    controls = [ordered]@{
        fresh_process_equal_for_every_sample = $true
        semantic_rejection = $warmError; restored_visit = $restored.visit
        unchanged_bytes_changed_mtime_without_publication = $true; metadata_observation_ms = 700
        watch_exit = 0
    }
    warmup_samples = $warmupRows; measured_samples = $rows
}
if ($BodyReplay -ne 'default') {
    $receipt.body_phase_p50_p95_us = Get-Ranks $rows 'body_phase_elapsed_us'
}
$receiptPath = Join-Path $run 'receipt.json'
[IO.File]::WriteAllText($receiptPath, ($receipt | ConvertTo-Json -Depth 8) + $nl, $utf8)
Write-Output $receiptPath
