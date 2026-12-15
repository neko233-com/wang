#requires -Version 7.2
# Compile-only Hosted fixture. Do not run from production builds or write into
# the checkout. A source, line ending, signature or output change needs review.
[CmdletBinding()]
param([Parameter(Mandatory)][string] $OutputDirectory)

Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'
if (-not $IsWindows -or -not [System.IO.Path]::IsPathFullyQualified($OutputDirectory)) {
    throw 'Provide an existing absolute private Windows staging directory.'
}
$checkout = [System.IO.Path]::TrimEndingDirectorySeparator(
    [System.IO.Path]::GetFullPath((Join-Path $PSScriptRoot '../../../..'))
)
$source = Join-Path $checkout 'crates/wang-aot/src'
$stage = Get-Item -LiteralPath $OutputDirectory -Force
if ($stage -isnot [System.IO.DirectoryInfo] -or
    [System.IO.Directory]::GetFileSystemEntries($stage.FullName).Length -ne 0) {
    throw 'Staging directory must be empty.'
}
for ($dir = $stage; $null -ne $dir; $dir = $dir.Parent) {
    if ($dir.FullName -eq $checkout -or ($dir.Attributes -band [System.IO.FileAttributes]::ReparsePoint)) {
        throw 'Use a private staging directory outside the checkout without reparse points.'
    }
}
$utf8 = [System.Text.UTF8Encoding]::new($false, $true)
$crlf = [string][char]13 + [char]10

function Get-Sha([byte[]] $Bytes) {
    return [System.Convert]::ToHexString([System.Security.Cryptography.SHA256]::HashData($Bytes))
}
function Read-PinnedLines([string] $Name, [string] $Sha) {
    $bytes = [System.IO.File]::ReadAllBytes((Join-Path $source $Name))
    if ((Get-Sha $bytes) -cne $Sha) { throw "Raw source changed: $Name" }
    return $utf8.GetString($bytes).Split($crlf)
}

# Exact 1-based inclusive intervals from 5ed2289 / 8ea0973 (CRLF).
# All decoder and record bytes are verbatim. No Win32 declarations from
# runtime.c, FS TLS, second reactor, task bodies or graph operations.
$r = @(Read-PinnedLines 'runtime.c' '8B9DC801BD1E1890BAE0F0E344969BF1522F3DA773316D308E410DCF99FAA50A')
$t = @(Read-PinnedLines 'task_terminal_fs.inc' '00ABC8E6774C1C65846A2EA3F20E1E319B41DE634B9C2DCAB4CA5AF42F9D898C')
$projection = [System.Collections.Generic.List[string]]::new()
foreach ($interval in @((23..122), (129..139), (1900..1988), @(1996), (1998..2001))) {
    foreach ($n in $interval) { $projection.Add($r[$n - 1]) }
}
# Declarations only: exact parameter types, trailing opening brace to semicolon.
foreach ($n in 22, 90) {
    $line = $t[$n - 1]
    if (-not $line.EndsWith(' {')) { throw "Unexpected terminal declaration line $n" }
    $projection.Add($line.Substring(0, $line.Length - 2) + ';')
}

$bytes = $utf8.GetBytes(($projection -join $crlf) + $crlf)
$digest = 'E49AC17CE1583647B217AE555FE937419FBF6FDF92905F154DDDA8764F484B3E'
if ($projection.Count -ne 207 -or $bytes.Length -ne 8746 -or (Get-Sha $bytes) -cne $digest) {
    throw 'Hosted projection does not match the reviewed cut.'
}
$path = Join-Path $stage.FullName 'wk1_hosted_projection.inc'
$stream = [System.IO.File]::Open($path, [System.IO.FileMode]::CreateNew,
    [System.IO.FileAccess]::Write, [System.IO.FileShare]::None)
try { $stream.Write($bytes, 0, $bytes.Length) } finally { $stream.Dispose() }
if ((Get-Sha ([System.IO.File]::ReadAllBytes($path))) -cne $digest) {
    throw 'Staged bytes changed.'
}
[pscustomobject]@{ Path = $path; Bytes = $bytes.Length; SHA256 = $digest }
