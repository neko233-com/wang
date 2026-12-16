#requires -Version 7.4
[CmdletBinding(DefaultParameterSetName = 'Player')]
param(
    [Parameter(Mandatory, ParameterSetName = 'Player')][string]$Wang,
    [Parameter(Mandatory, ParameterSetName = 'HostedIdleC')][string]$HostedIdleCPlan,
    [Parameter(Mandatory, ParameterSetName = 'HostedIdleC')][string]$HostedIdleCPlanSha256,
    [Parameter(Mandatory, ParameterSetName = 'HostedIdleC')][string]$HostedIdleCScratchRoot
)
if ($PSCmdlet.ParameterSetName -ceq 'HostedIdleC') {
    & (Join-Path $PSScriptRoot 'verify-windows-hosted-idle-c.ps1') -Plan $HostedIdleCPlan -PlanSha256 $HostedIdleCPlanSha256 -ScratchRoot $HostedIdleCScratchRoot
    return
}
$ErrorActionPreference = 'Stop'
$PSNativeCommandUseErrorActionPreference = $true
if (!$IsWindows -or [Runtime.InteropServices.RuntimeInformation]::ProcessArchitecture -ne 'X64') { throw 'This fixture requires Windows x64.' }
$cli = (Resolve-Path -LiteralPath $Wang).Path
$hostDll = Join-Path (Split-Path -Parent $cli) 'wang_host.dll'
$embedDll = Join-Path (Split-Path -Parent $cli) 'wang_embed.dll'
if (!(Test-Path -LiteralPath $hostDll) -or !(Test-Path -LiteralPath $embedDll)) {
    throw 'Build the Wang workspace so both Rust host DLLs are available.'
}
$work = [IO.Directory]::CreateDirectory("$PSScriptRoot/../build/hot-player/$([guid]::NewGuid().ToString('N'))").FullName
$src = "$PSScriptRoot/../examples/hello.wang"
$fixture = Join-Path $work '插件.wang'
$archive = Join-Path $work '更新.wanglib'
[IO.File]::WriteAllText($fixture, 'fn main() { Io.Println("plugin-once"); }')
& $cli build-lib $fixture -o $archive
& $cli build-lib $fixture --target android -o "$work/android.wanglib"
$prior = $env:WANG_HOST_RUNTIME
$priorHostCc = $env:WANG_AOT_CC
$env:WANG_AOT_CC = $null

function Build-Player([string]$Name,[string]$HostRuntime,[switch]$NoPlugins) {
    $env:WANG_HOST_RUNTIME = $HostRuntime
    $dest = Join-Path $work $Name
    if ($NoPlugins) { & $cli build-bin $src -o $dest --no-plugins | Out-Host }
    else { & $cli build-bin $src -o $dest | Out-Host }
    $receipt = Get-Content -LiteralPath (Join-Path $dest 'wang.pack.json') -Raw | ConvertFrom-Json -AsHashtable
    if ($receipt.target -cne 'bin-aot' -or !$receipt.retention.pe_runtime) {
        throw "Expected a self-linked Cranelift player: $dest"
    }
    (Resolve-Path -LiteralPath (Join-Path $dest 'hello.exe')).Path
}

function Invoke-Player([string]$Player,[string]$Archive,[switch]$EmptyPlugin) {
    $start = [Diagnostics.ProcessStartInfo]::new($Player)
    $start.UseShellExecute = $false
    $start.CreateNoWindow = $true
    $start.WorkingDirectory = $work
    $start.RedirectStandardOutput = $true
    $start.RedirectStandardError = $true
    [void]$start.Environment.Remove('WANG_PLUGIN')
    [void]$start.Environment.Remove('WANG_PLUGIN_ONCE')
    if ($EmptyPlugin) { $start.Environment['WANG_PLUGIN'] = '' }
    if ($Archive) {
        $start.Environment['WANG_PLUGIN'] = $Archive
        $start.Environment['WANG_PLUGIN_ONCE'] = '1'
    }
    $child = [Diagnostics.Process]::Start($start)
    try {
        $stdout = $child.StandardOutput.ReadToEndAsync()
        $stderr = $child.StandardError.ReadToEndAsync()
        if (!$child.WaitForExit(30000)) { throw "Timed out: $Player" }
        [pscustomobject]@{ exit = $child.ExitCode; out = $stdout.Result.Trim(); err = $stderr.Result }
    } finally {
        if (!$child.HasExited) { $child.Kill(); $child.WaitForExit() }
        $child.Dispose()
    }
}

try {
    $pack = Build-Player 'embedded' $hostDll
    if (Test-Path -LiteralPath (Join-Path (Split-Path $pack) 'wang_host.dll')) {
        throw 'Bundled test must not have a host DLL beside the executable.'
    }
    $cold = Invoke-Player $pack ''
    $empty = Invoke-Player $pack '' -EmptyPlugin
    $once = Invoke-Player $pack $archive
    $rejected = Invoke-Player $pack "$work/android.wanglib"
    if ($cold.exit -ne 0 -or $cold.out -cne 'hello wang, total = 10' -or
        $empty.exit -ne 0 -or $empty.out -cne 'hello wang, total = 10' -or
        $once.exit -ne 0 -or $once.out -cne 'plugin-once' -or
        $rejected.exit -eq 0 -or $rejected.out -or $rejected.err -notmatch 'target') {
        throw "Embedded startup mismatch: cold=$cold empty=$empty once=$once wrongTarget=$rejected"
    }

    $native = Build-Player 'native-only' $hostDll -NoPlugins
    $unplugged = Invoke-Player $native $archive
    if ($unplugged.exit -ne 0 -or $unplugged.out -cne 'hello wang, total = 10') {
        throw "No-plugins player used the plugin slot: $unplugged"
    }

    $wrong = Build-Player 'wrong-abi' $embedDll
    $bad = Invoke-Player $wrong $archive
    if ($bad.exit -ne 127 -or $bad.out -or $bad.err -notmatch 'ABI mismatch') {
        throw "A host with the wrong ABI was not rejected: $bad"
    }

    $sidecar = Build-Player 'sidecar' "$work/not-present.dll"
    Copy-Item -LiteralPath $hostDll -Destination "$work/wang_host.dll"
    $cwdHost = Invoke-Player $sidecar $archive
    if ($cwdHost.exit -ne 127 -or $cwdHost.out -or $cwdHost.err -notmatch 'cannot load') {
        throw "Player searched its working directory for the host: $cwdHost"
    }
    Copy-Item -LiteralPath $hostDll -Destination (Join-Path (Split-Path $sidecar) 'wang_host.dll')
    $sibling = Invoke-Player $sidecar $archive
    if ($sibling.exit -ne 0 -or $sibling.out -cne 'plugin-once') {
        throw "Sibling host failed: $sibling"
    }
    & "$PSScriptRoot/verify-player-reload.ps1" -Wang $cli -Player $pack
    'Windows native player: default, one-shot, ABI/target rejection, package-local host and live replacement passed.'
} finally {
    $env:WANG_HOST_RUNTIME = $prior
    $env:WANG_AOT_CC = $priorHostCc
}
