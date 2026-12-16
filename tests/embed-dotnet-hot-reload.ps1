#Requires -Version 7.3
[CmdletBinding()]
param(
    [string] $Wang = './target/debug/wang.exe',
    [string] $Embed = './target/debug/wang_embed.dll'
)
$ErrorActionPreference = 'Stop'
$PSNativeCommandUseErrorActionPreference = $true

if (!$IsWindows -or [System.Runtime.InteropServices.RuntimeInformation]::ProcessArchitecture -ne 'X64') {
    throw 'Run this .NET P/Invoke smoke on Windows x64 with a matching Wang DLL.'
}

$repository = Split-Path -Parent $PSScriptRoot
Push-Location $repository
try {
    $cli = (Get-Item -LiteralPath $Wang).FullName
    $library = (Get-Item -LiteralPath $Embed).FullName
    $env:DOTNET_NOLOGO = '1'
    $env:DOTNET_CLI_TELEMETRY_OPTOUT = '1'
    $sdk = (& dotnet --version).Trim()
    if ($sdk -notmatch '^([0-9]+)\.([0-9]+)\.' -or [int]$Matches[1] -lt 8) {
        throw "Expected an installed .NET SDK 8 or newer, got $sdk."
    }
    $env:WangSmokeFramework = "net$($Matches[1]).$($Matches[2])"
    $output = Join-Path $repository "target/embed-dotnet-hot-reload/$([guid]::NewGuid().ToString('N'))"
    $null = New-Item -ItemType Directory -Path $output
    $fixtures = [ordered]@{
        v1 = @'
hot var counter: int = 10;
fn version() -> int { return 1; }
fn echo(value: string) -> string { return value; }
fn current() -> int { return counter; }
fn payload() -> List<List<int>> {
    let inner: List<int> = List.New();
    inner.Push(117);
    let outer: List<List<int>> = List.New();
    outer.Push(inner);
    return outer;
}
fn bump() -> int { counter = counter + 1; return counter; }
'@
        provisional = @'
extern fn publish_host(value: int) -> int;
hot var counter: int = 900;
fn stage() -> int {
    counter += 200;
    let sent = publish_host(counter);
    Panic("candidate failed after a host callback");
    return sent;
}
let startup = stage();
fn version() -> int { return 3; }
'@
        v2 = @'
extern fn publish_host(value: int) -> int;
hot var counter: int = 100;
fn version() -> int { return 2; }
fn bump() -> int { counter = counter + 1; return counter; }
fn publish() -> int { return publish_host(counter); }
fn payload() -> List<List<int>> {
    let inner: List<int> = List.New();
    inner.Push(229);
    let outer: List<List<int>> = List.New();
    outer.Push(inner);
    return outer;
}
'@
        incompatible = @'
hot var counter: string = "bad";
fn version() -> int { return 3; }
'@
    }
    foreach ($fixture in $fixtures.GetEnumerator()) {
        $source = Join-Path $output "$($fixture.Key).wang"
        [System.IO.File]::WriteAllText($source, $fixture.Value)
        & $cli build-lib $source -o (Join-Path $output "$($fixture.Key).wanglib")
    }

    $project = Join-Path $PSScriptRoot 'embed-dotnet-hot-reload/EmbedDotnetHotReload.csproj'
    $artifacts = Join-Path $output 'artifacts'
    $bin = Join-Path $output 'bin'
    # There are no NuGet dependencies. Limit restoration to the bundled SDK
    # targeting packs and this run's local output directory.
    & dotnet build $project --artifacts-path $artifacts --output $bin --source $output
    & dotnet (Join-Path $bin 'EmbedDotnetHotReload.dll') $library (Join-Path $output 'v1.wanglib') (Join-Path $output 'v2.wanglib') (Join-Path $output 'incompatible.wanglib') (Join-Path $output 'provisional.wanglib')
}
finally {
    Pop-Location
}
