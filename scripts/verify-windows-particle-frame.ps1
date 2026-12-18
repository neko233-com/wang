
#requires -Version 7.5
param(
    [string]$Wang = "$PSScriptRoot/../target/debug/wang.exe",
    [switch]$Measure
)
$ErrorActionPreference = 'Stop'
if (!$IsWindows -or [Runtime.InteropServices.RuntimeInformation]::OSArchitecture -ne 'X64') {
    throw 'This focused proof requires Windows x64'
}
$root = Split-Path $PSScriptRoot
$fixture = "$root/benchmarks/wang/particle_frame"
$work = [IO.Directory]::CreateDirectory("$root/build/particle-frame/$([guid]::NewGuid().ToString('N'))").FullName
$cli = (Get-Item -LiteralPath $Wang).FullName
$fixtureLeaf = @{ clock = 'Clock.wang'; allocation = 'Allocation.wang'; timing = 'Timing.wang' }

function Invoke-Hidden([string]$Exe, [string[]]$Arguments, [string]$Name,
                       [switch]$Arena, [switch]$Hosted) {
    $info = [Diagnostics.ProcessStartInfo]::new()
    $info.FileName = $Exe
    $info.WorkingDirectory = $work
    $info.UseShellExecute = $false
    $info.CreateNoWindow = $true
    $info.RedirectStandardOutput = $true
    $info.RedirectStandardError = $true
    [void]$info.Environment.Remove('WANG_AOT_CC')
    [void]$info.Environment.Remove('WANG_AOT_MEMSTATS')
    $info.Environment['WANG_RETENTION_DETAILS'] = '1'
    if ($Arena) { $info.Environment['WANG_AOT_MEMSTATS'] = '1' }
    if ($Hosted) { $info.Environment['WANG_AOT_CC'] = 'cl.exe' }
    foreach ($arg in $Arguments) { $info.ArgumentList.Add($arg) }

    $process = [Diagnostics.Process]::Start($info)
    try {
        $stdout = $process.StandardOutput.ReadToEndAsync()
        $stderr = $process.StandardError.ReadToEndAsync()
        if (!$process.WaitForExit(120000)) {
            $process.Kill()
            throw "$Name timed out"
        }
        $out = "$work/$Name.stdout"
        $err = "$work/$Name.stderr"
        [IO.File]::WriteAllText($out, $stdout.GetAwaiter().GetResult())
        $errors = $stderr.GetAwaiter().GetResult()
        [IO.File]::WriteAllText($err, $errors)
        [pscustomobject]@{ ExitCode = $process.ExitCode; Stdout = $out; Stderr = $errors }
    } finally { $process.Dispose() }
}

function Require-Success($Run, [switch]$Quiet, [switch]$Arena, [string]$Archive) {
    $stderrOk = !$Run.Stderr -or $Arena
    if ($Archive) {
        $sourceLeaf = $fixtureLeaf[$Archive]
        if (!$sourceLeaf) { throw 'Unknown archive fixture role' }
        $name = [regex]::Escape([IO.Path]::GetFileNameWithoutExtension($sourceLeaf))
        $entry = [regex]::Escape($sourceLeaf)
        $stderrOk = $Run.Stderr -cmatch "\A\[wanglib\] installed $name v[^\r\n ]+ \(\d+ module\(s\), entry $entry\)\r?\n\z"
    }
    if ($Run.ExitCode -or !$stderrOk -or ($Quiet -and (Get-Item -LiteralPath $Run.Stdout).Length)) {
        throw "Unexpected result $($Run.ExitCode) ($($Run.Stdout)): $($Run.Stderr)"
    }
}

function Build-DefaultPe([string]$Name, [bool]$UsesClock) {
    $dir = "$work/$Name"
    $result = Invoke-Hidden $cli @('build', "$fixture/$($fixtureLeaf[$Name])", '--no-plugins', '-o', $dir) "$Name-build"
    Require-Success $result
    $pack = Get-Content -LiteralPath "$dir/wang.pack.json" -Raw | ConvertFrom-Json
    $image = $pack.retention.image
    if ($pack.target -cne 'bin-aot' -or !$pack.retention.pe_runtime -or $image.format -cne 'Pe' -or
        !$image.file -or !$image.imports.symbols) {
        throw "Missing actual default PE evidence for $Name"
    }
    foreach ($symbol in 'QueryPerformanceCounter', 'QueryPerformanceFrequency') {
        $count = 0
        foreach ($item in $image.imports.symbols) {
            if ($item[1] -ceq $symbol) {
                if ($item[0] -ine 'kernel32.dll') { throw "Unexpected library for $symbol" }
                $count++
            }
        }
        if ($count -ne [int]$UsesClock) { throw "Unexpected import $symbol count $count in $Name" }
    }
    return (Get-Item -LiteralPath (Join-Path $dir $image.file)).FullName
}

function Build-Archive([string]$Name) {
    $archive = "$work/$Name.wanglib"
    $result = Invoke-Hidden $cli @('build-lib', "$fixture/$($fixtureLeaf[$Name])", '-o', $archive) "$Name-archive-build"
    Require-Success $result
    return $archive
}

function Arena-Counts($run) {
    Require-Success $run -Quiet -Arena
    $pattern = '\Awang-memstats alloc_n=(?<a>\d+) alloc_bytes=(?<ab>\d+) free_n=(?<f>\d+) free_bytes=(?<fb>\d+) cur_bytes=(?<c>\d+) peak_bytes=(?<p>\d+)\r?\n\z'
    if ($run.Stderr -cnotmatch $pattern) { throw "Expected one arena record: $($run.Stderr)" }
    return [ordered]@{
        alloc_n = [long]$Matches.a; alloc_bytes = [long]$Matches.ab
        free_n = [long]$Matches.f; free_bytes = [long]$Matches.fb
        cur_bytes = [long]$Matches.c; peak_bytes = [long]$Matches.p
    }
}

$clock = Build-DefaultPe 'clock' $true
Require-Success (Invoke-Hidden $cli @('run', "$fixture/Clock.wang") 'clock-source') -Quiet
$clockArchive = Build-Archive 'clock'
Require-Success (Invoke-Hidden $cli @('run', $clockArchive) 'clock-archive') -Quiet -Archive 'clock'
$clockStats = Arena-Counts (Invoke-Hidden $clock @() 'clock-native' -Arena)
if ($clockStats.alloc_n -or $clockStats.free_n) { throw 'Clock-only native run touched the Wang arena' }

$hosted = Invoke-Hidden $cli @('build', "$fixture/Clock.wang", '--no-plugins', '-o', "$work/hosted") 'clock-hosted' -Hosted
if ($hosted.ExitCode -ne 1 -or $hosted.Stderr -cnotmatch 'Time\.NowUs requires the default Windows x64 MSVC native backend' -or
    (Test-Path -LiteralPath "$work/hosted/wang.pack.json")) {
    throw 'Expected explicit checked refusal for the unsupported hosted override'
}

$reject = "$work/deterministic.wang"
[IO.File]::WriteAllText($reject, ('@Deterministic fn observe() -> int64 { return Time.NowUs(); }' + [char]10 + 'fn main() {}'))
$denied = Invoke-Hidden $cli @('check', $reject, '--json') 'clock-deterministic'
$diagnostics = Get-Content -LiteralPath $denied.Stdout -Raw | ConvertFrom-Json
if ($denied.ExitCode -ne 1 -or $diagnostics.ok -or 'E_EFFECT_UNPROVEN' -cnotin $diagnostics.diagnostics.code) {
    throw 'Clock read did not retain its rejection from @Deterministic'
}

$alloc = Build-DefaultPe 'allocation' $false
Require-Success (Invoke-Hidden $cli @('run', "$fixture/Allocation.wang", '--', '1') 'allocation-source') -Quiet
$allocArchive = Build-Archive 'allocation'
Require-Success (Invoke-Hidden $cli @('run', $allocArchive, '--', '1') 'allocation-archive') -Quiet -Archive 'allocation'
$setup = Arena-Counts (Invoke-Hidden $alloc @('0') 'allocation-native-setup' -Arena)
$loop = Arena-Counts (Invoke-Hidden $alloc @('1') 'allocation-native-loop' -Arena)
$churn = Arena-Counts (Invoke-Hidden $alloc @('2') 'allocation-native-churn' -Arena)
foreach ($key in 'alloc_n', 'alloc_bytes', 'free_n', 'free_bytes') {
    if ($loop[$key] -ne $setup[$key]) { throw "Quiet fixed SoA replay changed instrumented $key" }
}
if ($setup.alloc_n -le 0 -or $churn.alloc_n -le $loop.alloc_n) {
    throw 'Expected charged setup and a positive churn control'
}
[ordered]@{ clock_only = $clockStats; setup = $setup; quiet_loop = $loop; churn = $churn } |
    ConvertTo-Json -Depth 4 | Set-Content -LiteralPath "$work/arena.json"
"Windows clock and quiet SoA arena checks passed ($work)."

function Read-Timing($Run, [string]$Archive) {
    Require-Success $Run -Archive $Archive
    $steps = [long[]]::new(10000)
    $empty = [long[]]::new(10000)
    $row = 0
    foreach ($line in [IO.File]::ReadLines($Run.Stdout)) {
        if ($row -ge $steps.Length -or $line -cnotmatch '\A(?<i>\d+),(?<step>\d+),(?<empty>\d+)\z' -or
            [int]$Matches.i -ne $row) { throw "Invalid sample row $row in $($Run.Stdout)" }
        $steps[$row] = [long]$Matches.step
        $empty[$row] = [long]$Matches.empty
        $row++
    }
    if ($row -ne $steps.Length) { throw "Expected 10000 samples in $($Run.Stdout)" }
    function Get-Distribution([long[]]$Values) {
        [Array]::Sort($Values)
        # Nearest-rank percentiles: ceil(p*N)-1 with N = 10000.
        [ordered]@{ n = $Values.Length; p50 = $Values[4999]; p95 = $Values[9499]; p99 = $Values[9899]; max = $Values[-1] }
    }
    [ordered]@{ unit = 'us'; step = Get-Distribution $steps; consecutive_reads = Get-Distribution $empty }
}

if ($Measure) {
    $timing = Build-DefaultPe 'timing' $true
    $timingArchive = Build-Archive 'timing'
    $report = [ordered]@{
        source_vm = Read-Timing (Invoke-Hidden $cli @('run', "$fixture/Timing.wang") 'timing-source')
        archive_vm = Read-Timing (Invoke-Hidden $cli @('run', $timingArchive) 'timing-archive') -Archive 'timing'
        default_pe = Read-Timing (Invoke-Hidden $timing @() 'timing-native')
    }
    $report | ConvertTo-Json -Depth 5 | Set-Content -LiteralPath "$work/timing.json"
    "Observed frame work and timer overhead separately; no latency threshold ($work/timing.json)."
}
