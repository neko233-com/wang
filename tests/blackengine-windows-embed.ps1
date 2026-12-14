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
    & $exe $archive
}
finally {
    Pop-Location
}
