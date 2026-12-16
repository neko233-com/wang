# Closed recipe for two separately owned producer jobs. This script does not
# launch a compiler/assembler, create a file, or read/write normal assets.
[CmdletBinding()]
param(
    [Parameter(Mandatory)][string]$Scratch,
    [Parameter(Mandatory)][string]$Cl,
    [Parameter(Mandatory)][ValidatePattern('^[a-fA-F0-9]{64}$')][string]$ClSha256,
    [Parameter(Mandatory)][string]$Ml64,
    [Parameter(Mandatory)][ValidatePattern('^[a-fA-F0-9]{64}$')][string]$Ml64Sha256
)

$ErrorActionPreference = 'Stop'

function Assert-LocalPath([string]$Path, [bool]$Directory) {
    if ($Path -notmatch '^[A-Za-z]:\\' -or $Path -cne [IO.Path]::GetFullPath($Path)) {
        throw "expected canonical absolute local path: $Path"
    }
    $item = Get-Item -LiteralPath $Path
    if (($item -is [IO.DirectoryInfo]) -ne $Directory) { throw "unexpected input kind: $Path" }
    $cursor = $item
    while ($cursor) {
        if ($cursor.Attributes -band [IO.FileAttributes]::ReparsePoint) {
            throw "reparse path is not a production object input: $Path"
        }
        $cursor = if ($cursor -is [IO.DirectoryInfo]) { $cursor.Parent } else { $cursor.Directory }
    }
    return $item.FullName
}

function Get-Pin([string]$Path) {
    $item = Get-Item -LiteralPath $Path
    if ($item.PSIsContainer -or $item.Length -le 0) { throw "empty input: $Path" }
    [ordered]@{
        path = $item.FullName
        bytes = $item.Length
        sha256 = (Get-FileHash -LiteralPath $item.FullName -Algorithm SHA256).Hash
    }
}

$repo = Split-Path -Parent $PSScriptRoot
$crate = Join-Path $repo 'crates\wang-aot'
$src = (Assert-LocalPath (Join-Path $crate 'src') $true).TrimEnd('\')
$scratchRoot = (Assert-LocalPath $Scratch $true).TrimEnd('\')
if ($scratchRoot.Length -le 3 -or $scratchRoot -eq $repo -or $scratchRoot.StartsWith($repo.TrimEnd('\')+'\',
        [StringComparison]::OrdinalIgnoreCase)) { throw 'object scratch must be outside this checkout' }

$clExe = Assert-LocalPath $Cl $false
$mlExe = Assert-LocalPath $Ml64 $false
if ($clExe -notmatch '\\Hostx64\\x64\\cl\.exe$' -or $mlExe -notmatch '\\Hostx64\\x64\\ml64\.exe$' -or
    (Split-Path -Parent $clExe) -ne (Split-Path -Parent $mlExe)) {
    throw 'supply the separately pinned, matching MSVC Hostx64/x64 tools'
}
$compiler = Get-Pin $clExe
$assembler = Get-Pin $mlExe
if ($compiler.sha256 -ne $ClSha256 -or $assembler.sha256 -ne $Ml64Sha256) {
    throw 'MSVC tool SHA-256 mismatch'
}

$runtimeObj = Join-Path $scratchRoot 'runtime-deadline-fs-x64-windows.obj'
$stackObj = Join-Path $scratchRoot 'runtime-deadline-chkstk-x64-windows.obj'
if ((Test-Path -LiteralPath $runtimeObj) -or (Test-Path -LiteralPath $stackObj)) {
    throw 'the exact two output slots must not exist'
}

# A deliberate bounded superset (conditional local includes included) of C
# inputs. Run the future pinned job with actual include evidence; compare
# this closure before/after and prove the measured object itself separately.
$queue = [Collections.Generic.Queue[string]]::new()
$seen = [Collections.Generic.HashSet[string]]::new([StringComparer]::OrdinalIgnoreCase)
$queue.Enqueue((Join-Path $src 'typed_deadline_win64_runtime.c'))
while ($queue.Count) {
    $file = Assert-LocalPath ($queue.Dequeue()) $false
    if (!$file.StartsWith($src+'\',[StringComparison]::OrdinalIgnoreCase)) {
        throw "local C include escaped the source boundary: $file"
    }
    if (!$seen.Add($file)) { continue }
    if ($seen.Count -gt 48) { throw 'unexpected runtime source closure size' }
    foreach ($line in Get-Content -LiteralPath $file) {
        if ($line -match '^\s*#\s*include\s*"([^"]+)"') {
            $header = [IO.Path]::GetFullPath((Join-Path (Split-Path -Parent $file) $Matches[1]))
            if (!$header.StartsWith($src+'\',[StringComparison]::OrdinalIgnoreCase)) {
                throw "local C include escaped the source boundary: $header"
            }
            $queue.Enqueue($header)
        }
    }
}
$runtimeSources = @($seen | Sort-Object | ForEach-Object { Get-Pin $_ })
$stackSource = Get-Pin (Assert-LocalPath (Join-Path $src 'chkstk.asm') $false)

[ordered]@{
    schema = 'wang-win64-typed-deadline-producer-plan/1'
    compiled = $false
    disjoint_roles = $true
    cwd = $crate
    unset_environment = @('CL','_CL_','ML','ML64','LINK','_LINK_')
    runtime = [ordered]@{
        input_pins = $runtimeSources
        tool = $compiler
        argv = @('/nologo','/O2','/Gy','/Gw','/GS-','/Zl','/Brepro','/TC','/showIncludes','/c',
            'src\typed_deadline_win64_runtime.c',"/Fo$runtimeObj")
        expected_output = $runtimeObj
    }
    stack = [ordered]@{
        input_pins = @($stackSource)
        tool = $assembler
        argv = @('/nologo','/c',"/Fo$stackObj",'src\chkstk.asm')
        expected_output = $stackObj
    }
} | ConvertTo-Json -Depth 9
