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
    throw 'Use Windows x64 MSVC developer pwsh.'
}
$root = Split-Path -Parent $PSScriptRoot
$consumer = (Get-Item -LiteralPath $BlackEngine).FullName
$engineCommit = 'e327269880170ce1f89eb864b68b651c4beb895f'
$demoCommit = 'f9b541a406c63b11ec42c9849e5071852d42b26f'
Push-Location $root
try {
    $cli = (Get-Item -LiteralPath $Wang).FullName
    $library = (Get-Item -LiteralPath $Embed).FullName
    $imports = (Get-Item -LiteralPath "$library.lib").FullName
    $output = (New-Item -ItemType Directory -Path "target/blackengine-windows-snapshot/$([guid]::NewGuid().ToString('N'))").FullName
    $zip = Join-Path $output 'demo.zip'
    $oldFetch = $env:GIT_NO_LAZY_FETCH
    try {
        $env:GIT_NO_LAZY_FETCH = '1'
        # The test schema names its input identities. Refuse changed template or
        # staging sources; never use arbitrary consumer worktrees as this schema.
        & git -C $consumer diff --quiet $engineCommit -- templates/catalog.json templates/gameplay.wang.in tools/stage-game.ps1 tools/stage-framework.ps1
        $meta = Get-Content -LiteralPath (Join-Path $consumer 'templates/catalog.json') -Raw | ConvertFrom-Json
        $demo = @($meta.templates | Where-Object id -CEQ 'demo3d')
        if ($demo.Count -ne 1 -or $demo[0].source -cne 'demos/BlackEngine-Demo3D' -or $demo[0].revision -cne $demoCommit) {
            throw 'V1 test adapter requires the exact local Demo3D template pin.'
        }
        & git -C (Join-Path $consumer $demo[0].source) archive --format=zip "--output=$zip" $demoCommit -- src
    }
    finally { $env:GIT_NO_LAZY_FETCH = $oldFetch }
    $project = Join-Path $output 'template'
    [IO.Compression.ZipFile]::ExtractToDirectory($zip, $project)
    Copy-Item -LiteralPath (Join-Path $consumer 'templates/gameplay.wang.in') -Destination (Join-Path $project 'src/gameplay.wang')
    [IO.File]::WriteAllText((Join-Path $project 'blackengine.project.json'), '{"template":"demo3d"}')
    $stage = Join-Path $output 'stage'
    $src = (New-Item -ItemType Directory -Path (Join-Path $stage 'src')).FullName
    $entry = Join-Path $src 'windows_player.wang'
    [IO.File]::WriteAllText($entry, 'fn main() {}')
    & (Join-Path $consumer 'tools/stage-game.ps1') -Project $project -Stage $stage -Entry $entry -GameplayOnly
    $original = [IO.File]::ReadAllText($entry)
    $adapter = [IO.File]::ReadAllText((Join-Path $PSScriptRoot 'blackengine-demo3d-snapshot.wang.in'))
    [IO.File]::WriteAllText($entry, 'import "project/demo3d.wang" as snap_demo;' + [char]10 + $original + [char]10 + $adapter)
    $archive = Join-Path $output 'snapshot-player.wanglib'
    & $cli build-lib $entry -o $archive

    $exe = Join-Path $output 'snapshot-smoke.exe'
    Copy-Item -LiteralPath $library -Destination (Join-Path $output 'wang_embed.dll')
    & cl.exe /nologo /std:c++17 /EHsc /W4 /WX "/I$(Join-Path $root 'examples/embed')" "/Fo$(Join-Path $output 'snapshot.obj')" "/Fe$exe" (Join-Path $PSScriptRoot 'blackengine-windows-snapshot.cpp') $imports /link /MACHINE:X64
    $record = Join-Path $output 'session.wnr'
    $future = Join-Path $output 'expected-frames.bin'
    # Two processes. Do not inspect a real user's saves or launch a renderer.
    & $exe save $archive $record $future
    & $exe restore $archive $record $future
}
finally { Pop-Location }
