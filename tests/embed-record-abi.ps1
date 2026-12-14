#Requires -Version 7.3
[CmdletBinding()]
param(
    [string] $Wang = './target/debug/wang.exe',
    [string] $Embed = './target/debug/wang_embed.dll'
)
$ErrorActionPreference = 'Stop'
$PSNativeCommandUseErrorActionPreference = $true
if (!$IsWindows -or [System.Runtime.InteropServices.RuntimeInformation]::ProcessArchitecture -ne 'X64') {
    throw 'Run this record ABI smoke in a Windows x64 MSVC developer pwsh.'
}

$root = Split-Path -Parent $PSScriptRoot
Push-Location $root
try {
    $cli = (Get-Item -LiteralPath $Wang).FullName
    $library = (Get-Item -LiteralPath $Embed).FullName
    $imports = (Get-Item -LiteralPath "$library.lib").FullName
    $output = Join-Path $root "target/embed-record-abi/$([guid]::NewGuid().ToString('N'))"
    $null = New-Item -ItemType Directory -Path $output
    $exe = Join-Path $output 'record-smoke.exe'
    Copy-Item -LiteralPath $library -Destination (Join-Path $output 'wang_embed.dll')
    & cl.exe /nologo /std:c11 /W4 /WX "/I$(Join-Path $root 'examples/embed')" "/Fo$(Join-Path $output 'host.obj')" "/Fe$exe" (Join-Path $PSScriptRoot 'embed-record-abi.c') $imports

    $fixtures = [ordered]@{
        v1 = @'
@WangRecord(id = "game.room", version = 1)
class Room {
    @WangField(id = 3) label: string;
    @WangField(id = 1) hp: int32;
    @WangField(id = 2) retired: bool;
}
var saved: Room = new Room { label: "王", hp: -15, retired: true };
fn current() -> int { return saved.hp as int; }
fn apply(value: Room) { saved = value; }
fn expose() -> Room { return saved; }
'@
        v2 = @'
@WangRecord(id = "game.room", version = 2)
@WangReservedField(id = 2, wire = "bool")
class RenamedRoom {
    @WangField(id = 1) health: int32;
    @WangField(id = 3) title: string;
}
var saved: RenamedRoom = new RenamedRoom { health: 77, title: "new" };
fn current() -> int { return saved.health as int; }
fn apply(value: RenamedRoom) { saved = value; }
fn expose() -> RenamedRoom { return saved; }
'@
        v3 = @'
@WangRecord(id = "game.room", version = 3)
@WangReservedField(id = 2)
class RenamedRoom {
    @WangField(id = 1) health: int32;
    @WangField(id = 3) title: string;
    @WangField(id = 4)
    @default(30)
    level: int;
}
var saved: RenamedRoom = new RenamedRoom { health: 99, title: "v3", level: 50 };
fn current() -> int { return saved.health as int; }
fn apply(value: RenamedRoom) { saved = value; }
fn expose() -> RenamedRoom { return saved; }
'@
    }
    $fixtures['v2_legacy'] = $fixtures.v2.Replace('@WangReservedField(id = 2, wire = "bool")', '@WangReservedField(id = 2)')
    $archives = @{}
    foreach ($fixture in $fixtures.GetEnumerator()) {
        $source = Join-Path $output "$($fixture.Key).wang"
        [IO.File]::WriteAllText($source, $fixture.Value)
        $archives[$fixture.Key] = Join-Path $output "$($fixture.Key).wanglib"
        & $cli build-lib $source -o $archives[$fixture.Key]
    }
    $old = Join-Path $output 'v1.record'
    $new = Join-Path $output 'v2.record'
    & $exe write $archives.v1 $old unused
    & $exe write $archives.v2 $new unused
    $golden = '574E4752010967616D652E726F6F6D010000000300010000000404000000F1FFFFFF02000000010100000001030000000C03000000E78E8B'
    $bytes = [IO.File]::ReadAllBytes($old)
    if ([Convert]::ToHexString($bytes) -cne $golden) {
        throw "unexpected writer V1 golden record: $([Convert]::ToHexString($bytes))"
    }
    & $exe read $archives.v1 $old '-15'
    & $exe read $archives.v2 $old '-15'
    & $exe read $archives.v2_legacy $old '-15'
    & $exe read $archives.v2 $new '77'
    & $exe read $archives.v1 $new reject
    & $exe read $archives.v3 $old reject
    & $exe read $archives.v3 $new reject

    # Canonical header has 21 bytes. First field's tag starts at 25.
    # Preserve input length in the wrong-type case, so it reaches the tag check.
    $wrong = Join-Path $output 'wrong-tag.record'
    $bytes[25] = 8
    [IO.File]::WriteAllBytes($wrong, $bytes)
    & $exe read $archives.v2 $wrong reject
    $bytes[25] = 4
    # The retired bool has tag 1 at offset 38 and one byte of payload.
    # int8 tag 2 accepts that same value/length. Only the pinned reader rejects.
    $retiredWrong = Join-Path $output 'wrong-retired-tag.record'
    $substituted = [byte[]]$bytes.Clone()
    $substituted[38] = 2
    [IO.File]::WriteAllBytes($retiredWrong, $substituted)
    & $exe read $archives.v2_legacy $retiredWrong '-15'
    & $exe read $archives.v2 $retiredWrong reject
    $malformedRetired = Join-Path $output 'invalid-retired-payload.record'
    $substituted[38] = 1
    $substituted[43] = 2
    [IO.File]::WriteAllBytes($malformedRetired, $substituted)
    & $exe read $archives.v2 $malformedRetired reject
    $truncated = Join-Path $output 'truncated.record'
    [IO.File]::WriteAllBytes($truncated, [byte[]]$bytes[0..($bytes.Length - 2)])
    & $exe read $archives.v2 $truncated reject
    # For this golden frame, writer version starts at 15 and the last ID at 44.
    $sets = @(
        @{ name = 'unknown-id'; offset = 44; value = 4 },
        @{ name = 'duplicate-id'; offset = 44; value = 2 },
        @{ name = 'current-version-tombstone'; offset = 15; value = 2 }
    )
    foreach ($case in $sets) {
        $edited = [byte[]]$bytes.Clone()
        $edited[$case.offset] = $case.value
        $file = Join-Path $output "$($case.name).record"
        [IO.File]::WriteAllBytes($file, $edited)
        & $exe read $archives.v2 $file reject
    }
    Write-Output 'Independent Windows C processes: V1 golden bytes, V1/V2 read matrix, pinned retired tags, no invented defaults and no partial writes/registration.'
}
finally {
    Pop-Location
}
