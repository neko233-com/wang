#Requires -Version 7.5
[CmdletBinding()]
param(
    [Parameter(Mandatory)][string] $BlackEngine,
    [string] $Wang = './target/debug/wang.exe',
    [string] $Embed = './target/debug/wang_embed.dll'
)
$ErrorActionPreference = 'Stop'
$PSNativeCommandUseErrorActionPreference = $true
if (!$IsWindows -or [System.Runtime.InteropServices.RuntimeInformation]::ProcessArchitecture -ne 'X64') {
    throw 'Use Windows x64 developer pwsh with the existing MSVC and Node installations.'
}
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
    & (Join-Path $consumer 'tools/stage-game.ps1') -Project $project -Stage $stage -Entry $entry -GameplayOnly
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
    & (Join-Path $consumer 'tools/windows/emit-log.ps1') -Unit $unit
    & (Join-Path $consumer 'tools/windows/emit-wgl.ps1') -Unit $unit -Sprites
    $keys = & (Join-Path $consumer 'tools/keyboard-map.ps1') -Map $null -Sprites
    & (Join-Path $consumer 'tools/windows/emit-keyboard.ps1') -Unit $unit -KeyboardMap $keys -Sprites
    Add-Content -LiteralPath $unit -Encoding utf8NoBOM -Value @'
using BePresentation = BeWGL;
#include "blackengine-windows-embed.cpp"
'@
    $runDir = (New-Item -ItemType Directory -Path (Join-Path $output 'isolated-run')).FullName
    $exe = Join-Path $runDir 'BlackEngineEmbedSprites.exe'
    Push-Location -LiteralPath $output
    try {
        @('301 RCDATA "sprites.betex"','311 RCDATA "sprites.wanglib"') | Set-Content -LiteralPath player.rc -Encoding ascii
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
