# Focused local Windows PowerShell test; no Wang or compiler, and no tree cleanup.
[CmdletBinding()]
param()
$ErrorActionPreference = 'Stop'
Import-Module (Join-Path $PSScriptRoot '../lib/windows-small-package-fixture.psm1')

function Expect-Failure([scriptblock]$Operation, [string]$Message) {
    try { & $Operation } catch {
        if (!$_.Exception.Message.Contains($Message)) { throw }
        return
    }
    throw "Expected failure: $Message"
}

function Read-Fixture([string]$File) {
    [IO.File]::Open($File, [IO.FileMode]::Open, [IO.FileAccess]::Read,
        [IO.FileShare]::ReadWrite -bor [IO.FileShare]::Delete)
}

$full = [byte[]]::new(8MB)
$full[0] = 21
$full[-1] = 43
$state = @{ Path = $null; Calls = 0 }
$answer = Invoke-WangSmallPackageFixture -Files @{'client.wanglib' = $full} -Body {
    param($Paths)
    $state.Path = $Paths['client.wanglib']
    $state.Calls++
    $reader = Read-Fixture $state.Path
    try {
        if ($reader.Length -ne 8MB -or $reader.ReadByte() -ne 21) { throw 'Wrong physical fixture bytes.' }
        $reader.Position = $reader.Length - 1
        if ($reader.ReadByte() -ne 43) { throw 'Wrong final fixture byte.' }
    } finally { $reader.Dispose() }
    'boundary-ok'
}
if ($answer -cne 'boundary-ok' -or $state.Calls -ne 1 -or [IO.File]::Exists($state.Path)) {
    throw 'Boundary fixture did not retire after success.'
}

# The total, not just each leaf, is bounded. A violation must never enter Body.
Expect-Failure {
    Invoke-WangSmallPackageFixture -Files ([ordered]@{'client.wanglib' = $full; 'overflow.bin' = [byte[]]@(1)}) -Body {
        $state.Calls++
        throw 'Over-budget callback was reached.'
    }
} 'exceeds 8 MiB'
if ($state.Calls -ne 1) { throw 'Over-budget invocation reached its callback.' }

# Keep an independent original leaf alive: only the second invocation's two
# CreateNew handles can be retired, including when Body throws its first error.
$outer = @{ Path = $null; Inner = @() }
$answer = Invoke-WangSmallPackageFixture -Files @{'keep.bin' = [byte[]]@(91)} -Body {
    param($Paths)
    $outer.Path = $Paths['keep.bin']
    Expect-Failure {
        Invoke-WangSmallPackageFixture -Files @{'a.bin' = [byte[]]@(1); 'b.bin' = [byte[]]@(2)} -Body {
            param($Inner)
            $outer.Inner = @($Inner.Values)
            throw 'original fixture failure'
        }
    } 'original fixture failure'
    if ($outer.Inner.Count -ne 2 -or @($outer.Inner | Where-Object { [IO.File]::Exists($_) }).Count) {
        throw 'Owned inner fixture survived failure.'
    }
    $keep = Read-Fixture $outer.Path
    try { if ($keep.ReadByte() -ne 91) { throw 'External fixture was changed.' } }
    finally { $keep.Dispose() }
    'failure-cleanup-ok'
}
if ($answer -cne 'failure-cleanup-ok' -or [IO.File]::Exists($outer.Path)) {
    throw 'Outer fixture did not retire after success.'
}
