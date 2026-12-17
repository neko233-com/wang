#Requires -Version 7.4
# Windows x64 scalar-frame role only; this is not the typed deadline recipe.
# Read-only prerequisite: verifies inputs and emits argv. Runs no tools,
# reserves no file, creates no receipt of production, and grants no role.
[CmdletBinding()]
param(
    [Parameter(Mandatory)][string]$Scratch,
    [Parameter(Mandatory)][string]$MsvcBin,
    [Parameter(Mandatory)][hashtable]$MsvcSha256,
    [Parameter(Mandatory)][string]$Python,
    [Parameter(Mandatory)][ValidatePattern('^[0-9a-fA-F]{64}$')][string]$PythonSha256
)

$ErrorActionPreference = 'Stop'
$utf8 = [Text.UTF8Encoding]::new($false, $true)
$ordinal = [StringComparison]::OrdinalIgnoreCase

function Get-PlainPath([string]$Path, [bool]$Directory) {
    if ($Path -notmatch '^[A-Z]:\\' -or $Path.Substring(2).Contains(':') -or
        $Path.Contains(';') -or $Path -cne [IO.Path]::GetFullPath($Path)) {
        throw "expected a canonical absolute local path: $Path"
    }
    $item = Get-Item -LiteralPath $Path -Force
    if (($item -is [IO.DirectoryInfo]) -ne $Directory -or
        !$item.FullName.Equals($Path, [StringComparison]::OrdinalIgnoreCase)) {
        throw "unexpected path or file kind: $Path"
    }
    for ($part = $item; $null -ne $part;) {
        if ($part.Attributes -band [IO.FileAttributes]::ReparsePoint) {
            throw "reparse point is not an allowed producer input: $Path"
        }
        $part = if ($part -is [IO.DirectoryInfo]) { $part.Parent } else { $part.Directory }
    }
    $item.FullName
}

function Hex([byte[]]$Bytes) {
    [Convert]::ToHexString($Bytes).ToLowerInvariant()
}

function Read-PinnedInput([string]$Path, [long]$MaxBytes, [switch]$Text) {
    $path = Get-PlainPath $Path $false
    $stream = [IO.File]::Open($path, [IO.FileMode]::Open, [IO.FileAccess]::Read, [IO.FileShare]::Read)
    try {
        $length = $stream.Length
        if ($length -le 0 -or $length -gt $MaxBytes) { throw "input size out of bounds: $path" }
        if ($Text) {
            $bytes = [byte[]]::new([int]$length)
            $stream.ReadExactly($bytes, 0, $bytes.Length)
            # Only checkout EOL conversion is allowed. Emit the exact raw
            # bytes' digest separately, for the future job to bind what it reads.
            $canonical = $utf8.GetBytes($utf8.GetString($bytes).Replace([string][char]13 + [char]10, [string][char]10))
            return [ordered]@{
                path = $path; bytes = $length
                sha256 = Hex ([Security.Cryptography.SHA256]::HashData($bytes))
                canonical_lf_bytes = $canonical.Length
                canonical_lf_sha256 = Hex ([Security.Cryptography.SHA256]::HashData($canonical))
            }
        }
        [ordered]@{ path = $path; bytes = $length
            sha256 = Hex ([Security.Cryptography.SHA256]::HashData($stream)) }
    } finally {
        $stream.Dispose()
    }
}

$repo = Get-PlainPath ([IO.Path]::GetFullPath((Join-Path $PSScriptRoot '..\..\..'))) $true
$crate = Get-PlainPath (Join-Path $repo 'crates\wang-aot') $true
$scratchRoot = Get-PlainPath $Scratch $true
if ($scratchRoot.Length -le 3 -or $scratchRoot.Equals($repo, $ordinal) -or
    $scratchRoot.StartsWith($repo + '\', $ordinal) -or $repo.StartsWith($scratchRoot + '\', $ordinal) -or
    @(Get-ChildItem -LiteralPath $scratchRoot -Force).Count -ne 0) {
    throw 'require a new empty object scratch directory outside the checkout'
}

$tools = Get-PlainPath $MsvcBin $true
if ($tools -notmatch '\\bin\\Hostx64\\x64$') { throw 'require matching MSVC Hostx64/x64 tools' }
$names = @('cl.exe', 'c1.dll', 'c2.dll', 'ml64.exe')
if ($MsvcSha256.Count -ne $names.Count) { throw 'require exactly four independently measured MSVC pins' }
$msvc = [ordered]@{}
foreach ($leaf in $names) {
    $expected = $MsvcSha256[$leaf]
    if ($expected -isnot [string] -or $expected -notmatch '^[0-9a-fA-F]{64}$') {
        throw "missing independent MSVC digest: $leaf"
    }
    $pin = Read-PinnedInput (Join-Path $tools $leaf) 134217728
    if ($pin.sha256 -ne $expected) { throw "MSVC digest mismatch: $leaf" }
    $msvc[$leaf] = $pin
}
$py = Read-PinnedInput $Python 134217728
if ([IO.Path]::GetFileName($py.path) -ine 'python.exe' -or $py.sha256 -ne $PythonSha256) {
    throw 'require a separately pinned python.exe and matching digest'
}

# Current reviewed source closure (includes inactive local fixture headers,
# but no fixture translation unit). Values are lengths/digests of real Git
# input bytes; they are NOT any expected candidate artifact digest.
$canonicalInputs = [ordered]@{
    'crates\wang-aot\src\runtime.c' = @(161585, 'd5bb42759ccf8a1bcac89fe94cc52665eb33a83cbc4b68c1400553e875056cc2')
    'crates\wang-aot\src\ordinary_worker_retire_fs.inc' = @(7850, '6f4a867a09f376b121e7f173cb1d435dbee3849380e849792cb3a49ba71318bc')
    'crates\wang-aot\src\resume_worker_retire_fs.inc' = @(6751, 'b396831dfb395f3ec6e1a2caad064a03cc205aa2ec6eccc122cb8eb864454cc5')
    'crates\wang-aot\src\deadline_runtime_fs.inc' = @(15393, '57d2d507ef22c733a2d705db595d89a3ef0da9b21fac419abbca0565701d5f15')
    'crates\wang-aot\src\deadline_queue.inc' = @(976, 'd9e68faff2bde64f7744b1487f56d555e6ad2e58198f8bad4921251635f6d17e')
    'crates\wang-aot\src\typed_deadline_custody_probe.inc' = @(12174, '40ddf02a35d65bd779f3a6d7153ea26ed509332ac87876cc10c0e32432877fdb')
    'crates\wang-aot\src\local_io_fs.inc' = @(17992, '8e3bfed6035f98ac6c7f3b265372fa6b9e5ff944c3505675f9c4ca58ea657af9')
    'crates\wang-aot\src\clock_us.h' = @(1595, '54210eb737672b5c302f0217e482feed8855a15c161a6baf1c2ec20fa1feca5e')
    'crates\wang-aot\src\plugin_windows.inc' = @(7311, 'd6e0dbe3340f444e234bc79d38bee7839da3da8d965c9a9ba39041665fd56f85')
    'crates\wang-aot\src\chkstk.asm' = @(1296, '7357827cc15c8057d97edb5c6327f0e44da4e3385e7dc1598119a276e8e6e902')
    'scripts\merge_chkstk.py' = @(6269, '6f8817893860f6ced0d9dbfd933506ab64e5d3ad528e436c9fe049b988952085')
    'crates\wang-aot\assets\runtime-fs-x64-windows.obj' = @(191964, 'd5fd83f6d16115cf9e89855f6d8bbef1fc731a76bc0c47dc0169b4c82f67b1fb')
}
$inputs = [ordered]@{}
$stock = 'crates\wang-aot\assets\runtime-fs-x64-windows.obj'
foreach ($rel in $canonicalInputs.Keys) {
    $expectedBytes, $expectedSha = $canonicalInputs[$rel]
    $pin = Read-PinnedInput (Join-Path $repo $rel) 2097152 -Text:($rel -ne $stock)
    if ($rel -eq $stock) { $length, $sha = $pin.bytes, $pin.sha256 }
    else { $length, $sha = $pin.canonical_lf_bytes, $pin.canonical_lf_sha256 }
    if ($length -ne $expectedBytes -or $sha -cne $expectedSha) { throw "reviewed input changed: $rel" }
    $inputs[$rel] = $pin
}

$os = Get-PlainPath $env:SystemRoot $true
$sys = Get-PlainPath (Join-Path $os 'System32') $true
# No implicit vcvars, CL/_CL_, INCLUDE, Python environment, SDK or inherited
# PATH. Future runner replaces, rather than overlays, its child environment.
# Fixed backend pins are not an attestation of all dynamically loaded DLLs:
# the producer must record their exact paths/digests (including Python).
$environment = [ordered]@{
    SystemRoot = $os; WINDIR = $os
    PATH = "$tools;$([IO.Path]::GetDirectoryName($py.path));$sys"
    TEMP = $scratchRoot; TMP = $scratchRoot
}
$asm = Join-Path $scratchRoot 'scalar-frame-chkstk.obj'
$stack = [ordered]@{
    tool = $msvc['ml64.exe'].path; cwd = $crate
    argv = @('/nologo', '/c', "/Fo$asm", 'src\chkstk.asm'); output = $asm
}
$roles = [ordered]@{}
foreach ($mode in @('off', 'on')) {
    $c = Join-Path $scratchRoot "scalar-frame-$mode-c.obj"
    $merged = Join-Path $scratchRoot "scalar-frame-$mode-merged.obj"
    $define = if ($mode -ceq 'on') { @('/DWANG_WIN64_TYPED_READY_V1=1') } else { @() }
    $roles[$mode] = [ordered]@{
        compile = [ordered]@{
            tool = $msvc['cl.exe'].path; cwd = $crate
            argv = @('/nologo', '/O2', '/Gy', '/Gw', '/GS-', '/Zl', '/Brepro', '/TC',
                '/DWANG_FREESTANDING', '/X', '/showIncludes') + @($define | Where-Object { $_ }) +
                @('/c', 'src\runtime.c', "/Fo$c")
            output = $c
        }
        merge = [ordered]@{
            tool = $py.path; cwd = $scratchRoot
            argv = @('-I', '-S', '-B', $inputs['scripts\merge_chkstk.py'].path, $c, $asm, $merged)
            output = $merged
        }
    }
}

[ordered]@{
    schema = 'wang-win64-scalar-frame-producer-plan/1'
    reviewed_inputs_ref = '2fdfe04402ff4eefe8f573193e7ca27f97060252'
    state = 'inputs-only'
    compiled = $false
    tools = $msvc; python = $py; source_inputs = $inputs
    replace_child_environment = $environment
    stack = $stack; roles = $roles
    required_later_evidence = [ordered]@{
        stages = @('stack', 'off.compile', 'on.compile', 'off.merge', 'on.merge')
        receipt_per_stage = @('completed exact argv/cwd/environment and exit status',
            'observed tool and loaded-module digests', 'input digests before/after',
            'actual local include trace for C, no new or external includes',
            'owned output path, actual length and SHA256')
        coff = 'AMD64 relocatable; owner definitions strong type-0x20 functions in executable file-backed sections'
        both_merged_require = @('mainCRTStartup', 'wang_typed_mainCRTStartup', 'wang_task_i32_root_enter',
            'wang_task_i32_submit', 'wang_task_i32_observe', 'wang_task_i32_fail', '__chkstk', '_chkstk')
        stack_require = 'one strong executable code definition each: __chkstk type 0x20, _chkstk alias type 0'
        off_merge_exact_sha256 = $inputs[$stock].sha256
        off_merge_exact_bytes = $inputs[$stock].bytes
        on_only_symbols = @('wang_task_i32_poll_ready_v1', 'wang_task_i32_run_frame_v1')
        selection = 'none; review real physical outcomes and exact role separately'
    }
} | ConvertTo-Json -Depth 12
