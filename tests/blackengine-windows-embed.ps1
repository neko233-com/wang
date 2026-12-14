#Requires -Version 7.5
[CmdletBinding()]
param(
    [Parameter(Mandatory)][string] $BlackEngine,
    [string] $Wang = './target/debug/wang.exe',
    [string] $Embed = './target/debug/wang_embed.dll',
    [switch] $Gameplay,
    [switch] $Wgl,
    [switch] $CookedPlayer,
    [switch] $D3D12
)
$ErrorActionPreference = 'Stop'
$PSNativeCommandUseErrorActionPreference = $true
if (!$IsWindows -or [System.Runtime.InteropServices.RuntimeInformation]::ProcessArchitecture -ne 'X64') {
    throw 'Use a Windows x64 MSVC developer pwsh.'
}
if ($D3D12 -and (!$CookedPlayer -or $Wgl)) {
    throw 'D3D12 requires -CookedPlayer and cannot be combined with -Wgl.'
}
if ($CookedPlayer) { $Gameplay = $true }
$gpuProbe = $Wgl -or $CookedPlayer
if ($gpuProbe -and !$Gameplay) { throw 'The hidden WGL probe requires the real -Gameplay poses.' }
$root = Split-Path -Parent $PSScriptRoot
$consumer = (Get-Item -LiteralPath $BlackEngine).FullName
$source = (Get-Item -LiteralPath (Join-Path $consumer 'src/windows_player.wang')).FullName
Push-Location $root
try {
    $cli = (Get-Item -LiteralPath $Wang).FullName
    $library = (Get-Item -LiteralPath $Embed).FullName
    $imports = (Get-Item -LiteralPath "$library.lib").FullName
    $output = Join-Path $root "target/blackengine-windows-embed/$([guid]::NewGuid().ToString('N'))"
    $null = New-Item -ItemType Directory -Path $output
    $archive = Join-Path $output 'windows_player.wanglib'
    # Compile the consumer's actual entry and transitive sources; nothing is
    # copied or generated in the consumer repository.
    if (!$CookedPlayer) { & $cli build-lib $source -o $archive }

    $name = if ($CookedPlayer) { 'BlackEngineEmbedPlayer.exe' } else { 'player-smoke.exe' }
    $exe = Join-Path $output $name
    Copy-Item -LiteralPath $library -Destination (Join-Path $output 'wang_embed.dll')
    $compile = @('/nologo','/std:c++17','/EHsc',"/I$(Join-Path $root 'examples/embed')",
                "/Fo$(Join-Path $output 'host.obj')","/Fe$exe")
    if ($gpuProbe) {
        $unit = Join-Path $output 'hidden-player.cpp'
        [IO.File]::WriteAllText($unit, @'
#define WANG_BE_GPU_PROBE 1
#define BE_PROJECT_GAME 1
#define BE_FRAME_COUNT 1
#include <windows.h>
#include <cstddef>
#include <cstdint>
#include <iostream>
#include <stdexcept>
#include <string>
#include <vector>
'@ + [Environment]::NewLine)
        # The unchanged BlackEngine emitters implement presentation. Frame
        # count mode deliberately disables journals.
        & (Join-Path $consumer 'tools/windows/emit-log.ps1') -Unit $unit
        if ($D3D12) {
            Add-Content -LiteralPath $unit -Encoding utf8NoBOM -Value '#define WANG_BE_D3D12 1'
            & (Join-Path $consumer 'tools/windows/emit-d3d12.ps1') -Unit $unit
            & (Join-Path $consumer 'tools/windows/emit-recovery.ps1') -Unit $unit
        }
        else {
            & (Join-Path $consumer 'tools/windows/emit-wgl.ps1') -Unit $unit
            Add-Content -LiteralPath $unit -Encoding utf8NoBOM -Value 'using BePresentation = BeWGL;'
        }
        if ($CookedPlayer) {
            Add-Content -LiteralPath $unit -Encoding utf8NoBOM -Value '#define WANG_BE_COOKED_PLAYER 1'
            $keys = & (Join-Path $consumer 'tools/keyboard-map.ps1') -Map $null
            & (Join-Path $consumer 'tools/windows/emit-keyboard.ps1') -Unit $unit -KeyboardMap $keys
        }
        Add-Content -LiteralPath $unit -Encoding utf8NoBOM -Value '#include "blackengine-windows-embed.cpp"'
        if (!$CookedPlayer) {
            & cl.exe @compile /W3 "/I$PSScriptRoot" $unit $imports /link /MACHINE:X64 /SUBSYSTEM:WINDOWS user32.lib gdi32.lib shell32.lib
        }
    }
    else {
        & cl.exe @compile /W4 /WX (Join-Path $PSScriptRoot 'blackengine-windows-embed.cpp') $imports /link /MACHINE:X64
    }
    if (!$Gameplay) {
        & $exe $archive
        return
    }
    $catalog = Get-Content -LiteralPath (Join-Path $consumer 'templates/catalog.json') -Raw | ConvertFrom-Json
    $demo = @($catalog.templates | Where-Object id -CEQ 'demo3d')
    if ($demo.Count -ne 1 -or $demo[0].source -cne 'demos/BlackEngine-Demo3D' -or
        $demo[0].revision -cnotmatch '^[a-f0-9]{40}$') {
        throw 'Expected a local pinned Demo3D source.'
    }
    $repo = Join-Path $consumer $demo[0].source
    $zip = Join-Path $output 'template.zip'
    $oldFetch = $env:GIT_NO_LAZY_FETCH
    try {
        $env:GIT_NO_LAZY_FETCH = '1'
        & git -C $repo archive --format=zip "--output=$zip" $demo[0].revision -- src
    }
    finally {
        $env:GIT_NO_LAZY_FETCH = $oldFetch
    }
    $project = Join-Path $output 'demo3d'
    [IO.Compression.ZipFile]::ExtractToDirectory($zip, $project)
    Copy-Item -LiteralPath (Join-Path $consumer 'templates/gameplay.wang.in') -Destination (Join-Path $project 'src/gameplay.wang')
    [IO.File]::WriteAllText((Join-Path $project 'blackengine.project.json'), '{"template":"demo3d"}')
    $stage = Join-Path $output 'stage'
    $stageSrc = New-Item -ItemType Directory -Path (Join-Path $stage 'src')
    $entry = Join-Path $stageSrc.FullName 'windows_player.wang'
    # The template's actual stage-game script appends the gameplay entry points.
    # This shell has no presentation entry, asset preparation, build, or GUI.
    [IO.File]::WriteAllText($entry, 'fn main() {}')
    & (Join-Path $consumer 'tools/stage-game.ps1') -Project $project -Stage $stage -Entry $entry -GameplayOnly
    $gameArchive = Join-Path $output 'demo3d-gameplay.wanglib'
    & $cli build-lib $entry -o $gameArchive
    if (!$gpuProbe) {
        & $exe $archive $gameArchive
        return
    }
    if ($CookedPlayer) {
        $plan = & (Join-Path $consumer 'tools/read-graph.ps1') -Graph (Join-Path $consumer 'assets/gameplay.graph.json')
        $mesh = Join-Path $output 'arena.bemesh'
        $tex = Join-Path $output 'arena.betex'
        $oldCompiler = $env:WANG_EXE
        try {
            $env:WANG_EXE = $cli
            & (Join-Path $consumer 'tools/cook-scene.ps1') -Scene $plan.Selected.scene -Tint $plan.Selected.rgb -OutFile $mesh
            & (Join-Path $consumer 'tools/cook-texture.ps1') -Texture $plan.Selected.texture -OutFile $tex
        }
        finally {
            $env:WANG_EXE = $oldCompiler
        }
        & (Join-Path $consumer 'tools/update-player.ps1') -Scene -ValidatePayload ([IO.File]::ReadAllBytes($mesh)) -PairedTexture ([IO.File]::ReadAllBytes($tex))
        Push-Location -LiteralPath $output
        try {
            $resources = @('301 RCDATA "arena.betex"','303 RCDATA "arena.bemesh"','311 RCDATA "demo3d-gameplay.wanglib"')
            if ($D3D12) {
                $fxc = (Get-Command fxc.exe -CommandType Application).Source
                & (Join-Path $consumer 'tools/windows/emit-hlsl.ps1') -Directory $output -Fxc $fxc
                $resources += '305 RCDATA "vertex.cso"','306 RCDATA "pixel.cso"'
            }
            $resources | Set-Content -LiteralPath player.rc -Encoding ascii
            & rc.exe /nologo /fo player.res player.rc
            & cl.exe @compile /W3 "/I$PSScriptRoot" $unit $imports player.res /link /MACHINE:X64 /SUBSYSTEM:WINDOWS user32.lib gdi32.lib shell32.lib
        }
        finally {
            Pop-Location
        }
    }
    $runDir = $output
    if ($CookedPlayer) {
        # Prove the executable has no startup dependency on the staged source,
        # loose archive or cooked assets: only the executable and DLL are present.
        $runDir = (New-Item -ItemType Directory -Path (Join-Path $output 'isolated-run')).FullName
        Copy-Item -LiteralPath $exe -Destination (Join-Path $runDir $name)
        Copy-Item -LiteralPath $library -Destination (Join-Path $runDir 'wang_embed.dll')
        $exe = Join-Path $runDir $name
    }
    $start = [Diagnostics.ProcessStartInfo]::new()
    $start.FileName = $exe
    $start.UseShellExecute = $false
    $start.CreateNoWindow = $true
    $start.WorkingDirectory = $runDir
    $start.RedirectStandardOutput = $true
    $start.RedirectStandardError = $true
    if (!$CookedPlayer) {
        $start.ArgumentList.Add($archive)
        $start.ArgumentList.Add($gameArchive)
    }
    $process = [Diagnostics.Process]::Start($start)
    try {
        $stdout = $process.StandardOutput.ReadToEndAsync()
        $stderr = $process.StandardError.ReadToEndAsync()
        if (!$process.WaitForExit(30000)) {
            $process.Kill()
            throw 'Hidden Windows GPU probe timed out.'
        }
        Write-Output ($stdout.GetAwaiter().GetResult().Trim())
        Write-Output ($stderr.GetAwaiter().GetResult().Trim())
        if ($process.ExitCode -ne 0) { throw "Hidden Windows GPU probe exited $($process.ExitCode)." }
    }
    finally {
        $process.Dispose()
    }
}
finally {
    Pop-Location
}
