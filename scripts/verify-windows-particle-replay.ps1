#requires -Version 7.5
param([string]$Wang = "$PSScriptRoot/../target/debug/wang.exe")
$ErrorActionPreference = 'Stop'
$PSNativeCommandUseErrorActionPreference = $false
if (!$IsWindows -or [Runtime.InteropServices.RuntimeInformation]::OSArchitecture -ne 'X64') {
    throw 'The focused particle replay proof requires Windows x64'
}
. "$PSScriptRoot/particle-replay-checkpoints.ps1"

$cli = (Get-Item -LiteralPath $Wang).FullName
$root = Split-Path $PSScriptRoot
$source = "$root/examples/particle_replay.wang"
$work = [IO.Directory]::CreateDirectory("$root/build/particle-replay/$([guid]::NewGuid().ToString('N'))").FullName
& $cli build $source --no-plugins -o "$work/bin" >"$work/build.stdout" 2>"$work/build.stderr"
if ($LASTEXITCODE) { throw "Particle native build failed: $work/build.stderr" }
$pack = Get-Content -LiteralPath "$work/bin/wang.pack.json" -Raw | ConvertFrom-Json
if ($pack.target -cne 'bin-aot' -or !$pack.retention.pe_runtime -or !$pack.retention.image.file) {
    throw 'Particle replay did not produce a default native PE receipt'
}
$exe = (Get-Item -LiteralPath (Join-Path "$work/bin" $pack.retention.image.file)).FullName

function RunReplay([string]$Name, [string]$Exe, [string[]]$Arguments) {
    $stdout = "$work/$Name.stdout"
    $stderr = "$work/$Name.stderr"
    Push-Location $work
    try {
        & $Exe @Arguments >$stdout 2>$stderr
        if ($LASTEXITCODE -or (Get-Item -LiteralPath $stderr).Length) {
            throw "Particle replay $Name failed, exit $LASTEXITCODE ($stderr)"
        }
    } finally { Pop-Location }
    return $stdout
}

function ExpectReplayDiagnostic([string]$Left, [string]$Right, [string]$Expected) {
    $actual = try { Assert-ParticleReplayCheckpoints $Left $Right } catch { $_.Exception.Message }
    if ($actual -cne $Expected) {
        throw "Expected replay diagnostic '$Expected', got '$actual'"
    }
}

$phase = '2'
$vm = RunReplay 'vm-phase2' $cli @('run', $source, '--', $phase)
$native = RunReplay 'native-phase2' $exe @($phase)
Assert-ParticleReplayCheckpoints $vm $native
$checkpoints = [IO.File]::ReadAllLines($vm)
if ($checkpoints[0] -cne '1:6782:-8855' -or $checkpoints[-1] -cne '10000:1106672:-868769') {
    throw 'Unexpected phase-2 weighted moments'
}

# Negative control is the same physical binary with a different actual input.
$other = RunReplay 'native-phase1' $exe @('1')
ExpectReplayDiagnostic $vm $other 'Particle replay frame 1: different checkpoints; VM=1:6782:-8855; native=1:6727:-8812'

# An internal record alteration cannot be spotted just by checking endpoints.
$at = 4999
$before = $checkpoints[$at]
$parts = $before.Split(':')
$after = '{0}:{1}:{2}' -f $parts[0], ([int64]$parts[1] + 1), $parts[2]
$checkpoints[$at] = $after
$altered = "$work/altered.stdout"
[IO.File]::WriteAllLines($altered, $checkpoints)
ExpectReplayDiagnostic $vm $altered "Particle replay frame 5000: different checkpoints; VM=$before; native=$after"

"Particle replay: 10000 identical phase-2 checkpoints; real phase mismatch localized to frame 1 and altered record to frame 5000 ($work)"
