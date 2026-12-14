#Requires -Version 7.4
[CmdletBinding()]
param(
    [Parameter(Mandatory)][string]$Library,
    [Parameter(Mandatory)][ValidateSet('Current', 'Incompatible')][string]$Case
)

$ErrorActionPreference = 'Stop'
if (!$IsWindows -or [Runtime.InteropServices.RuntimeInformation]::ProcessArchitecture -ne 'X64') {
    throw 'Use an x64 Windows pwsh process with the corresponding test DLL.'
}
if (![IO.Path]::IsPathFullyQualified($Library)) { throw 'Use the absolute path to the test DLL.' }
$binary = (Get-Item -LiteralPath $Library).FullName
$wrapper = Join-Path (Split-Path $PSScriptRoot -Parent) 'examples/embed/WangEmbed.cs'
$probe = Join-Path $PSScriptRoot 'embed-managed-callbacks/Host.cs'
Add-Type -LiteralPath @($wrapper, $probe) -CompilerOptions '/nullable:enable', '/optimize+'
[ManagedCallbackProbe]::Run($binary, $Case -eq 'Incompatible')
