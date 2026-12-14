#Requires -Version 7.3
[CmdletBinding()]
param([string] $Embed = './target/debug/wang_embed.dll')
$ErrorActionPreference = 'Stop'
$PSNativeCommandUseErrorActionPreference = $true
if (!$IsWindows -or [System.Runtime.InteropServices.RuntimeInformation]::ProcessArchitecture -ne 'X64') {
    throw 'Run this Embed handle smoke in a Windows x64 MSVC developer pwsh.'
}
$root = Split-Path -Parent $PSScriptRoot
Push-Location $root
try {
    $library = (Get-Item -LiteralPath $Embed).FullName
    $imports = (Get-Item -LiteralPath "$library.lib").FullName
    $output = Join-Path $root "target/embed-handle-abi/$([guid]::NewGuid().ToString('N'))"
    $null = New-Item -ItemType Directory -Path $output
    $exe = Join-Path $output 'embed-handle-smoke.exe'
    Copy-Item -LiteralPath $library -Destination (Join-Path $output 'wang_embed.dll')
    & cl.exe /nologo /std:c11 /W4 /WX "/I$(Join-Path $root 'examples/embed')" "/Fo$(Join-Path $output 'host.obj')" "/Fe$exe" (Join-Path $PSScriptRoot 'embed-handle-abi.c') $imports
    & $exe
}
finally {
    Pop-Location
}
