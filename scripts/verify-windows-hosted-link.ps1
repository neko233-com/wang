#requires -Version 7.4
[CmdletBinding()]
param([Parameter(Mandatory)][string]$Wang)
$ErrorActionPreference = 'Stop'
$PSNativeCommandUseErrorActionPreference = $true
if (!$IsWindows -or [Runtime.InteropServices.RuntimeInformation]::ProcessArchitecture -ne 'X64') {
    throw 'Windows x64 with MSVC and the Windows SDK is required.'
}
$wangExe = (Resolve-Path -LiteralPath $Wang).Path
$base = (Resolve-Path -LiteralPath "$PSScriptRoot/..").Path
$work = [IO.Directory]::CreateDirectory("$base/build/hosted-link/$([guid]::NewGuid().ToString('N'))").FullName

function Build([string]$Source, [string]$Destination, [bool]$ExpectSelfLink) {
    & $wangExe build $Source -o $Destination --no-plugins | Out-Host
    $pack = Get-Content -LiteralPath (Join-Path $Destination 'wang.pack.json') -Raw | ConvertFrom-Json -AsHashtable
    if ($pack.target -cne 'bin-aot' -or [bool]$pack.retention.pe_runtime -ne $ExpectSelfLink) {
        throw "Unexpected native link route: $Destination"
    }
}

function Run([string]$Exe, [string[]]$Arguments = @()) {
    $si = [Diagnostics.ProcessStartInfo]::new($Exe)
    $si.UseShellExecute = $false
    $si.CreateNoWindow = $true
    $si.WorkingDirectory = $work
    $si.RedirectStandardOutput = $true
    $si.RedirectStandardError = $true
    $si.StandardOutputEncoding = [Text.Encoding]::UTF8
    $si.StandardErrorEncoding = [Text.Encoding]::UTF8
    foreach ($arg in $Arguments) { $si.ArgumentList.Add($arg) }
    $process = [Diagnostics.Process]::Start($si)
    try {
        $stdout = $process.StandardOutput.ReadToEndAsync()
        $stderr = $process.StandardError.ReadToEndAsync()
        if (!$process.WaitForExit(20000)) {
            $process.Kill()
            throw "Timed out during hosted runtime verification: $Exe"
        }
        if ($process.ExitCode -ne 0) {
            throw "Verification program exited $($process.ExitCode): $($stderr.Result)"
        }
        return @{
            out = $stdout.Result.Replace([string][char]13+[char]10,[string][char]10)
            err = $stderr.Result.Replace([string][char]13+[char]10,[string][char]10)
        }
    } finally {
        $process.Dispose()
    }
}

function Check([hashtable]$Got, [hashtable]$Want, [string]$Label) {
    if ($Got.out -cne $Want.out -or $Got.err -cne $Want.err) {
        throw "Output mismatch ($Label): $($Got.out) / $($Got.err)"
    }
}

$previous = $env:WANG_AOT_CC
try {
    $hello = "$base/examples/Hello.wang"
    $panic = "$base/crates/wang-cli/tests/support/fallible_panic.wang"
    $wantHello = Run $wangExe @('run', $hello)
    $wantPanic = Run $wangExe @('run', $panic)
    if ($wantPanic.err -cne ("wang: task panic: scoped-ä-失败" + [char]10)) { throw 'Unexpected panic specimen diagnostic.' }

    $env:WANG_AOT_CC = '1'
    $hostHello = "$work/hosted-hello"
    Build $hello $hostHello $false
    $sync = @(Get-ChildItem -LiteralPath "$hostHello/.wang-aot" -Filter 'runtime_sync_*.obj' -File)
    if ($sync.Count -ne 1) { throw 'Expected one freshly built hosted sync object.' }
    $priorTime = $sync[0].LastWriteTimeUtc
    Check (Run "$hostHello/Hello.exe") $wantHello 'cold hosted hello'

    Build $hello $hostHello $false
    if ((Get-Item -LiteralPath $sync[0].FullName).LastWriteTimeUtc -ne $priorTime) {
        throw 'Warm link rebuilt the unchanged synchronization object.'
    }
    Check (Run "$hostHello/Hello.exe") $wantHello 'warm hosted hello'

    $hostPanic = "$work/hosted-panic"
    Build $panic $hostPanic $false
    Check (Run "$hostPanic/fallible_panic.exe") $wantPanic 'hosted fallible task'

    $env:WANG_AOT_CC = $null
    $selfHello = "$work/self-linked-hello"
    Build $hello $selfHello $true
    if (Test-Path -LiteralPath "$selfHello/.wang-aot") { throw 'Default self-link invoked the hosted compiler.' }
    Check (Run "$selfHello/Hello.exe") $wantHello 'default self-linked hello'
    $selfPanic = "$work/self-linked-panic"
    Build $panic $selfPanic $true
    Check (Run "$selfPanic/fallible_panic.exe") $wantPanic 'default self-linked fallible task'
    'Explicit Win64 hosted link: cold/warm hello, cache reuse and fallible task passed; default self-link unchanged.'
} finally {
    $env:WANG_AOT_CC = $previous
}
