#Requires -Version 7.5
[CmdletBinding()]
param(
    [Parameter(Mandatory)][string] $BlackEngine,
    [string] $Wang = './target/debug/wang.exe',
    [string] $Embed = './target/debug/wang_embed.dll',
    [switch] $Particles,
    [ValidateRange(16,128)][int] $BurstCount = 48,
    [switch] $D3D12
)
$ErrorActionPreference = 'Stop'
$PSNativeCommandUseErrorActionPreference = $true
if (!$IsWindows -or [System.Runtime.InteropServices.RuntimeInformation]::ProcessArchitecture -ne 'X64') {
    throw 'Use Windows x64 developer pwsh with the existing MSVC and Node installations.'
}
if (!$Particles -and $PSBoundParameters.ContainsKey('BurstCount')) { throw 'BurstCount requires -Particles.' }
$root = Split-Path -Parent $PSScriptRoot
$consumer = (Get-Item -LiteralPath $BlackEngine).FullName
Push-Location $root
try {
    $cli = (Get-Item -LiteralPath $Wang).FullName
    $library = (Get-Item -LiteralPath $Embed).FullName
    $imports = (Get-Item -LiteralPath "$library.lib").FullName
    $output = (New-Item -ItemType Directory -Path "target/blackengine-windows-sprites/$([guid]::NewGuid().ToString('N'))").FullName
    $meta = Get-Content -LiteralPath (Join-Path $consumer 'templates/catalog.json') -Raw | ConvertFrom-Json
    $demo = @($meta.templates | Where-Object id -CEQ 'demo2d')
    if ($demo.Count -ne 1 -or $demo[0].source -cne 'demos/BlackEngine-Demo2D' -or
        $demo[0].revision -cnotmatch '^[a-f0-9]{40}$') {
        throw 'Expected a local pinned Demo2D source.'
    }
    $repo = Join-Path $consumer $demo[0].source
    $zip = Join-Path $output 'template.zip'
    $oldFetch = $env:GIT_NO_LAZY_FETCH
    try {
        $env:GIT_NO_LAZY_FETCH = '1'
        Write-Output "Staging pinned Demo2D $($demo[0].revision) from a local Git object."
        & git -C $repo archive --format=zip "--output=$zip" $demo[0].revision -- src
    }
    finally { $env:GIT_NO_LAZY_FETCH = $oldFetch }
    $project = Join-Path $output ".be-create-$([guid]::NewGuid().ToString('N'))"
    [IO.Compression.ZipFile]::ExtractToDirectory($zip, $project)
    & (Join-Path $consumer 'templates/prepare.ps1') -Stage $project -Id demo2d
    Copy-Item -LiteralPath (Join-Path $consumer 'templates/sprites.wang.in') -Destination (Join-Path $project 'src/gameplay.wang')
    & (Join-Path $consumer 'templates/prepare-hit.ps1') -Stage $project
    [IO.File]::WriteAllText((Join-Path $project 'blackengine.project.json'), '{"template":"demo2d"}')
    $stage = Join-Path $output 'stage'
    $src = (New-Item -ItemType Directory -Path (Join-Path $stage 'src')).FullName
    $entry = Join-Path $src 'windows_player.wang'
    [IO.File]::WriteAllText($entry, 'fn main() {}')
    if ($Particles) {
        $assets = (New-Item -ItemType Directory -Path (Join-Path $project 'assets')).FullName
        # The official test-player-particles settings, with only a bounded
        # configurable count. These opt in to the actual production emitter.
        [ordered]@{format='blackengine.particles/1';enabled=$true;canvas=$true;
            seed=233;count=$BurstCount;life=48;interval=24;x=0;y=1000;z=0;rgb='FFB84D'} |
            ConvertTo-Json | Set-Content -LiteralPath (Join-Path $assets 'particles.json') -Encoding utf8NoBOM
        $particlesSrc = (New-Item -ItemType Directory -Path (Join-Path $src 'particles')).FullName
        foreach ($file in 'player_emitter.wang','vfx.wang') {
            Copy-Item -LiteralPath (Join-Path $consumer "src/particles/$file") -Destination $particlesSrc
        }
    }
    & (Join-Path $consumer 'tools/stage-game.ps1') -Project $project -Stage $stage -Entry $entry -GameplayOnly:(!$Particles)
    & $cli build-lib $entry -o (Join-Path $output 'sprites.wanglib')
    # Resolve the default texture used by this exact official template, not
    # assets in a mutable Demo2D working checkout.
    $graph = Get-Content -LiteralPath (Join-Path $consumer 'templates/sprites.graph.json') -Raw | ConvertFrom-Json
    if ($graph.default -cne 'main' -or $graph.packages.main -cnotcontains 'day' -or
        $graph.assets.day.texture -cne 'sprites.png') { throw 'Unexpected template atlas' }
    $atlas = Join-Path $output 'sprites.betex'
    & (Join-Path $consumer 'tools/cook-texture.ps1') -Texture (Join-Path $consumer 'assets/sprites.png') -OutFile $atlas
    & (Join-Path $consumer 'tools/update-player.ps1') -Texture -Sprites -ValidatePayload ([IO.File]::ReadAllBytes($atlas))

    $unit = Join-Path $output 'hidden-sprite-player.cpp'
    [IO.File]::WriteAllText($unit, @'
#define WANG_BE_GPU_PROBE 1
#define WANG_BE_SPRITE_PLAYER 1
#define BE_PROJECT_GAME 1
#define BE_PROJECT_SPRITES 1
#define BE_FRAME_COUNT 1
#include <windows.h>
#include <cstddef>
#include <cstdint>
#include <iostream>
#include <stdexcept>
#include <string>
#include <vector>
'@ + [Environment]::NewLine)
    if ($Particles) {
        # Exact established draw packet from emit-particles.ps1, also used
        # by BlackEngine's independent renderer checks. No legacy WValue glue.
        Add-Content -LiteralPath $unit -Encoding utf8NoBOM -Value @'
#define BE_PARTICLES 1
struct BeParticleBatch { unsigned count=0; bool canvas=false; float data[4096*8]; };
'@
    }
    & (Join-Path $consumer 'tools/windows/emit-log.ps1') -Unit $unit
    if ($D3D12) {
        Add-Content -LiteralPath $unit -Encoding ascii -Value '#define WANG_BE_D3D12 1'
        & (Join-Path $consumer 'tools/windows/emit-d3d12.ps1') -Unit $unit
        & (Join-Path $consumer 'tools/windows/emit-recovery.ps1') -Unit $unit
    }
    else {
        & (Join-Path $consumer 'tools/windows/emit-wgl.ps1') -Unit $unit -Sprites
        Add-Content -LiteralPath $unit -Encoding utf8NoBOM -Value 'using BePresentation = BeWGL;'
    }
    $keys = & (Join-Path $consumer 'tools/keyboard-map.ps1') -Map $null -Sprites
    & (Join-Path $consumer 'tools/windows/emit-keyboard.ps1') -Unit $unit -KeyboardMap $keys -Sprites
    Add-Content -LiteralPath $unit -Encoding utf8NoBOM -Value '#include "blackengine-windows-embed.cpp"'
    $runDir = (New-Item -ItemType Directory -Path (Join-Path $output 'isolated-run')).FullName
    $exe = Join-Path $runDir 'BlackEngineEmbedSprites.exe'
    Push-Location -LiteralPath $output
    try {
        $resources = @('301 RCDATA "sprites.betex"','311 RCDATA "sprites.wanglib"')
        if ($D3D12) {
            $fxc = (Get-Command fxc.exe -CommandType Application).Source
            & (Join-Path $consumer 'tools/windows/emit-hlsl.ps1') -Directory $output -Fxc $fxc -Sprites -Particles:$Particles
            $resources += '305 RCDATA "vertex.cso"','306 RCDATA "pixel.cso"'
            if ($Particles) { $resources += '307 RCDATA "particle-vs.cso"','308 RCDATA "particle-ps.cso"' }
        }
        $resources | Set-Content -LiteralPath player.rc -Encoding ascii
        & rc.exe /nologo /fo player.res player.rc
        & cl.exe /nologo /std:c++17 /EHsc /W3 "/I$(Join-Path $root 'examples/embed')" "/I$PSScriptRoot" "/Fo$(Join-Path $output 'host.obj')" "/Fe$exe" $unit $imports player.res /link /MACHINE:X64 /SUBSYSTEM:WINDOWS user32.lib gdi32.lib shell32.lib
    }
    finally { Pop-Location }
    Copy-Item -LiteralPath $library -Destination (Join-Path $runDir 'wang_embed.dll')
    $start = [Diagnostics.ProcessStartInfo]::new()
    $start.FileName = $exe
    $start.UseShellExecute = $false
    $start.CreateNoWindow = $true
    $start.WorkingDirectory = $runDir
    $start.RedirectStandardOutput = $true
    $start.RedirectStandardError = $true
    $proc = [Diagnostics.Process]::Start($start)
    try {
        $stdout = $proc.StandardOutput.ReadToEndAsync()
        $stderr = $proc.StandardError.ReadToEndAsync()
        if (!$proc.WaitForExit(30000)) {
            $proc.Kill()
            throw 'Hidden sprite player timed out.'
        }
        Write-Output ($stdout.GetAwaiter().GetResult().Trim())
        Write-Output ($stderr.GetAwaiter().GetResult().Trim())
        if ($proc.ExitCode -ne 0) { throw "Hidden sprite player exited $($proc.ExitCode)." }
    }
    finally { $proc.Dispose() }
}
finally { Pop-Location }
