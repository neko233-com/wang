#requires -Version 7.5
# A separate process lets us detect a crash, hang or runaway working set.
[CmdletBinding()]
param(
    [ValidateRange(32, 4096)][int]$WorkingSetMiB = 512,
    [ValidateRange(10, 3600)][int]$TimeoutSeconds = 600
)
$ErrorActionPreference = 'Stop'
$PSNativeCommandUseErrorActionPreference = $true

Push-Location (Split-Path $PSScriptRoot -Parent)
try {
    $env:CARGO_NET_OFFLINE = 'true'
    if ($IsWindows) { $env:RUSTUP_TOOLCHAIN ??= 'stable-x86_64-pc-windows-msvc' }
    $env:CARGO_PROFILE_DEV_DEBUG ??= '0'
    $env:CARGO_PROFILE_TEST_DEBUG ??= '0'
    # Resolve this build's actual executable, never an arbitrary cached hash.
    $messages = cargo test --locked --offline -p wang-core --test input_robustness --no-run --message-format=json-render-diagnostics
    if ($LASTEXITCODE) { throw "cargo test --no-run failed ($LASTEXITCODE)" }
    $bins = @($messages | ForEach-Object {
        $record = $_ | ConvertFrom-Json -AsHashtable
        if ($record.reason -eq 'compiler-artifact' -and $record.target.name -eq 'input_robustness' -and $record.executable) {
            $record.executable
        }
    })
    if ($bins.Count -ne 1) { throw "Expected one fresh test executable, found $($bins.Count)" }
    $start = [Diagnostics.ProcessStartInfo]::new($bins[0])
    $start.UseShellExecute = $false
    $start.CreateNoWindow = $true
    $start.RedirectStandardOutput = $true
    $start.RedirectStandardError = $true
    foreach ($arg in '--ignored','--exact','mutation_campaign','--nocapture') { $start.ArgumentList.Add($arg) }
    $watch = [Diagnostics.Stopwatch]::StartNew()
    $proc = [Diagnostics.Process]::Start($start)
    try {
        $stdout = $proc.StandardOutput.ReadToEndAsync()
        $stderr = $proc.StandardError.ReadToEndAsync()
        $peak = 0L
        while (!$proc.WaitForExit(25)) {
            $proc.Refresh()
            try {
                $peak = [Math]::Max($peak, $proc.WorkingSet64)
            } catch [InvalidOperationException] {
                if ($proc.HasExited) { break }
                throw
            }
            if ($peak -gt $WorkingSetMiB * 1MB) { throw "Input campaign exceeded $WorkingSetMiB MiB: $peak bytes" }
            if ($watch.Elapsed.TotalSeconds -gt $TimeoutSeconds) { throw "Input campaign exceeded $TimeoutSeconds seconds" }
        }
        $output = $stdout.GetAwaiter().GetResult()
        Write-Host $output
        $errors = $stderr.GetAwaiter().GetResult()
        if ($errors) { Write-Host $errors }
        if ($proc.ExitCode -ne 0 -or $output -cnotmatch 'seed=0x5eed1214 rounds=100000 ' -or $output -cnotmatch 'test result: ok\. 1 passed; 0 failed;') {
            throw "Missing or failed mutation campaign (exit $($proc.ExitCode))"
        }
        Write-Host ("Input gate: sampled working set {0:N2} MiB (limit {1}), {2:N1}s (limit {3})" -f ($peak / 1MB), $WorkingSetMiB, $watch.Elapsed.TotalSeconds, $TimeoutSeconds)
    } finally {
        if (!$proc.HasExited) {
            $proc.Kill()
            $proc.WaitForExit()
        }
        $proc.Dispose()
    }
} finally {
    Pop-Location
}
