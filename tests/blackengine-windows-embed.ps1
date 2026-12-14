#Requires -Version 7.5
[CmdletBinding()]
param(
    [Parameter(Mandatory)][string] $BlackEngine,
    [string] $Wang = './target/debug/wang.exe',
    [string] $Embed = './target/debug/wang_embed.dll',
    [switch] $Gameplay
)
$ErrorActionPreference = 'Stop'
$PSNativeCommandUseErrorActionPreference = $true
if (!$IsWindows -or [System.Runtime.InteropServices.RuntimeInformation]::ProcessArchitecture -ne 'X64') {
    throw 'Use a Windows x64 MSVC developer pwsh.'
}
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
    & cl.exe /nologo /std:c++17 /EHsc /W4 /WX "/I$(Join-Path $root 'examples/embed')" "/Fo$(Join-Path $output 'host.obj')" "/Fe$exe" (Join-Path $PSScriptRoot 'blackengine-windows-embed.cpp') $imports /link /MACHINE:X64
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
    & $exe $archive $gameArchive
}
finally {
    Pop-Location
}
