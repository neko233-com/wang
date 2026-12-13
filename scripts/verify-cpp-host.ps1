#requires -Version 7.4
# Exercise both ways BlackEngine consumes the same C++17 export. Optional
# cross-compiles are additional gates, not substitutes for launching a device.
[CmdletBinding()]
param(
    [Parameter(Mandatory)][string]$Wang,
    [string]$AndroidNdk,
    [switch]$AppleMobile
)
$ErrorActionPreference = 'Stop'
$PSNativeCommandUseErrorActionPreference = $true
$root = Split-Path $PSScriptRoot
$cli = (Get-Item -LiteralPath $Wang).FullName
if ($AndroidNdk) { $AndroidNdk = (Get-Item -LiteralPath $AndroidNdk).FullName }
$source = Join-Path $root 'examples/host_player.wang'
$adapter = [IO.File]::ReadAllText("$root/tests/cpp-host/adapter.inc")
$work = [IO.Directory]::CreateDirectory("$root/build/cpp-host/$([guid]::NewGuid().ToString('N'))").FullName
Write-Host "wang2cpp host artifacts: $work"

if ($IsWindows -and !(Get-Command cl.exe -ErrorAction SilentlyContinue)) {
    $vswhere = Join-Path ([Environment]::GetFolderPath('ProgramFilesX86')) 'Microsoft Visual Studio/Installer/vswhere.exe'
    $install = & $vswhere -latest -products '*' -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -property installationPath
    if (!$install) { throw 'Run from a Visual Studio developer PowerShell with x64 cl.exe' }
    & "$install/Common7/Tools/Launch-VsDevShell.ps1" -Arch amd64 -HostArch amd64 -SkipAutomaticLocation
}
$cpp = if ($env:CXX) { $env:CXX } else { 'c++' }
$cliArgs = @($source, '--emit-cpp', '--no-plugins', '--mode', 'app')
Push-Location $work
try {
    & $cli build-cpp @cliArgs -o exported
    & $cli build @cliArgs --target native -o alias
    $files = @(Get-ChildItem -LiteralPath exported -File -Filter '*.cpp')
    $aliasUnits = @(Get-ChildItem -LiteralPath alias -File -Filter '*.cpp')
    if ($files.Count -ne 1 -or $aliasUnits.Count -ne 1) { throw 'Expected exactly one C++ unit per export' }
    $unit = [IO.File]::ReadAllText($files[0].FullName)
    if ($unit -cne [IO.File]::ReadAllText($aliasUnits[0].FullName)) { throw 'C++ alias differs from build-cpp' }
    $seam = $unit.LastIndexOf('int main(int argc, char** argv)', [StringComparison]::Ordinal)
    if ($seam -lt 1 -or !$unit.Substring(0,$seam).TrimEnd().EndsWith('// WANG_HOST_ENTRY_V1')) {
        throw 'Missing or misplaced game host entry boundary'
    }
    if ($unit.Contains('wang_plugin_bootstrap(')) { throw 'Plugin host leaked into --no-plugins export' }
    # Copy the unit outside the export directory to catch missing includes.
    [IO.File]::WriteAllText("$work/player.cpp", $unit)
    [IO.File]::WriteAllText("$work/replaced.cpp", $unit.Substring(0,$seam) + $adapter)
    [IO.File]::WriteAllText("$work/included.cpp", '#include "player.cpp"' + [Environment]::NewLine + $adapter)
    Copy-Item -LiteralPath "$root/tests/cpp-host/runner.cpp" -Destination .
    if ($IsWindows) {
        $flags = @('/nologo','/std:c++17','/EHsc','/utf-8','/bigobj','/DWANG_MODE_APP')
        & cl.exe @flags player.cpp /Fe:player.exe
        & cl.exe @flags replaced.cpp /DWANG_PROBE_MAIN /Fe:replaced.exe
        & cl.exe @flags /LD included.cpp /Fe:player.dll
        & cl.exe @flags runner.cpp /Fe:runner.exe
    } else {
        $flags = @('-std=c++17','-pthread','-DWANG_MODE_APP')
        & $cpp @flags player.cpp -o player
        & $cpp @flags replaced.cpp -DWANG_PROBE_MAIN -o replaced
        if ($IsMacOS) {
            & $cpp @flags -dynamiclib -fPIC included.cpp -o libplayer.dylib
            & $cpp @flags runner.cpp -o runner
        } else {
            & $cpp @flags -shared -fPIC included.cpp -o libplayer.so
            & $cpp @flags runner.cpp -ldl -o runner
        }
    }
    $suffix = if ($IsWindows) { '.exe' } else { '' }
    & $cli run $source > vm.out
    & "./player$suffix" > player.out
    if ((Get-FileHash vm.out).Hash -ne (Get-FileHash player.out).Hash) { throw 'Player output differs from VM' }
    & "./replaced$suffix"
    & "./runner$suffix"
    Write-Host 'Standalone, replaced entry and shared player passed on host.'
    if ($AndroidNdk) {
        $hostTag = if ($IsWindows) { 'windows-x86_64' } elseif ($IsMacOS) { 'darwin-x86_64' } else { 'linux-x86_64' }
        $clang = Join-Path $AndroidNdk "toolchains/llvm/prebuilt/$hostTag/bin/clang++$suffix"
        foreach ($abi in 'aarch64','x86_64') {
            & $clang "--target=$abi-linux-android26" -std=c++17 -DWANG_MODE_APP -fPIC -shared -static-libstdc++ -fvisibility=hidden '-Wl,-z,defs,-z,max-page-size=16384' included.cpp -o "player-$abi.so"
        }
        Write-Host 'Android NDK: linked both ABIs, not installed or executed.'
    }
    if ($AppleMobile) {
        if (!$IsMacOS) { throw 'Apple mobile gate requires macOS with Xcode' }
        foreach ($sdk in 'iphoneos','iphonesimulator') {
            $triple = if ($sdk -eq 'iphoneos') { 'arm64-apple-ios15.0' } else { 'arm64-apple-ios15.0-simulator' }
            $sdkRoot = & xcrun --sdk $sdk --show-sdk-path
            & xcrun --sdk $sdk clang++ -target $triple -isysroot $sdkRoot -std=c++17 -DWANG_MODE_APP -c replaced.cpp -o "player-$sdk.o"
            & xcrun --sdk $sdk libtool -static -o "libplayer-$sdk.a" "player-$sdk.o"
        }
        Write-Host 'Apple mobile: arm64 device and simulator archives built, not executed.'
    }
} finally {
    Pop-Location
}
