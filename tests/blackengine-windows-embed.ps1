#Requires -Version 7.5
[CmdletBinding()]
param(
    [Parameter(Mandatory)][string] $BlackEngine,
    [string] $Wang = './target/debug/wang.exe',
    [string] $Embed = './target/debug/wang_embed.dll',
    [switch] $Gameplay,
    [switch] $Wgl
)
$ErrorActionPreference = 'Stop'
$PSNativeCommandUseErrorActionPreference = $true
if (!$IsWindows -or [System.Runtime.InteropServices.RuntimeInformation]::ProcessArchitecture -ne 'X64') {
    throw 'Use a Windows x64 MSVC developer pwsh.'
}
if ($Wgl -and !$Gameplay) { throw 'The hidden WGL probe requires the real -Gameplay poses.' }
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
    & $cli build-lib $source -o $archive

    $exe = Join-Path $output 'player-smoke.exe'
    Copy-Item -LiteralPath $library -Destination (Join-Path $output 'wang_embed.dll')
    $compile = @('/nologo','/std:c++17','/EHsc',"/I$(Join-Path $root 'examples/embed')",
                "/Fo$(Join-Path $output 'host.obj')","/Fe$exe")
    if ($Wgl) {
        $unit = Join-Path $output 'hidden-wgl.cpp'
        [IO.File]::WriteAllText($unit, @'
#define WANG_BE_WGL_PROBE 1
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
        # The unchanged BlackEngine scripts emit their actual GLSL and WGL
        # presentation adapter. Frame count mode deliberately disables journals.
        & (Join-Path $consumer 'tools/windows/emit-log.ps1') -Unit $unit
        & (Join-Path $consumer 'tools/windows/emit-wgl.ps1') -Unit $unit
        Add-Content -LiteralPath $unit -Encoding utf8NoBOM -Value '#include "blackengine-windows-embed.cpp"'
        & cl.exe @compile /W3 "/I$PSScriptRoot" $unit $imports /link /MACHINE:X64 /SUBSYSTEM:WINDOWS user32.lib gdi32.lib shell32.lib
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
    if (!$Wgl) {
        & $exe $archive $gameArchive
        return
    }
    $start = [Diagnostics.ProcessStartInfo]::new()
    $start.FileName = $exe
    $start.UseShellExecute = $false
    $start.CreateNoWindow = $true
    $start.WorkingDirectory = $output
    $start.RedirectStandardOutput = $true
    $start.RedirectStandardError = $true
    $start.ArgumentList.Add($archive)
    $start.ArgumentList.Add($gameArchive)
    $process = [Diagnostics.Process]::Start($start)
    try {
        $stdout = $process.StandardOutput.ReadToEndAsync()
        $stderr = $process.StandardError.ReadToEndAsync()
        if (!$process.WaitForExit(30000)) {
            $process.Kill()
            throw 'Hidden WGL probe timed out.'
        }
        Write-Output ($stdout.GetAwaiter().GetResult().Trim())
        Write-Output ($stderr.GetAwaiter().GetResult().Trim())
        if ($process.ExitCode -ne 0) { throw "Hidden WGL probe exited $($process.ExitCode)." }
    }
    finally {
        $process.Dispose()
    }
}
finally {
    Pop-Location
}
