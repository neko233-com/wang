#requires -Version 7.7
[CmdletBinding()]
param(
    [Parameter(Mandatory)][string]$Plan,
    [Parameter(Mandatory)][string]$PlanSha256,
    [Parameter(Mandatory)][string]$OutputDirectory,
    [ValidateRange(1, 4)][int]$Parallel = 4,
    [ValidateRange(0, 2)][int]$HeavySlots = 0,
    [switch]$Execute
)
Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'
$utf8 = [Text.UTF8Encoding]::new($false, $true)

function Need([bool]$Ok, [string]$Message) { if (!$Ok) { throw $Message } }
function ExactKeys($Object, [string[]]$Keys, [string]$Label) {
    Need ($Object -is [Collections.IDictionary] -and $Object.Count -eq $Keys.Count) "Wrong $Label fields"
    foreach ($k in $Keys) { Need (@($Object.Keys) -ccontains $k) "Missing exact $Label field $k" }
}
function RecordValue($Object, [string]$Key) {
    if ($Object -is [Collections.IDictionary] -and @($Object.Keys) -ccontains $Key) { return ,$Object[$Key] }
    return $null
}
function IsHash($Value) { $Value -is [string] -and $Value -cmatch '\A[0-9A-F]{64}\z' }
function IsJsonInteger($Value) { $Value -is [int] -or $Value -is [long] }
function IsName($Value) {
    $Value -is [string] -and $Value.Length -le 360 -and $Value -cmatch '\A[A-Za-z_][A-Za-z0-9_]*(?:::[A-Za-z_][A-Za-z0-9_]*)*\z'
}
function CheckMatrixPlan($Spec) {
    ExactKeys $Spec @('schema','source','tree','compile_bank','compile_sha256','runtime_inputs','cases') 'plan'
    Need ($Spec.schema -cin @('wang-windows-focused-matrix/1','wang-windows-focused-matrix/2') -and
          $Spec.source -cmatch '\A[a-f0-9]{40}\z' -and $Spec.tree -cmatch '\A[a-f0-9]{40}\z' -and
          $Spec.compile_bank -is [string] -and (IsHash $Spec.compile_sha256)) 'Wrong candidate or compile receipt pin'
    Need ($Spec.runtime_inputs -is [Collections.IDictionary] -and $Spec.runtime_inputs.Count -le 64) 'Wrong runtime input owners'
    foreach ($key in $Spec.runtime_inputs.Keys) {
        Need ($key -is [string] -and (IsHash $Spec.runtime_inputs[$key])) 'Invalid runtime input pin'
    }
    Need ($Spec.cases -is [array] -and $Spec.cases.Count -in (1..24)) 'Need one to twenty-four selected cases'
    $ids = [Collections.Generic.HashSet[string]]::new([StringComparer]::OrdinalIgnoreCase)
    $seen = [Collections.Generic.HashSet[string]]::new([StringComparer]::Ordinal)
    foreach ($c in $Spec.cases) {
        ExactKeys $c @('id','role','mode','selection','names','budget_ms') 'case'
        Need ($c.id -is [string] -and $c.id -cmatch '\A[a-z0-9][a-z0-9_-]{0,39}\z' -and
              $c.id -notmatch '\A(?:aux|con|nul|prn|com[0-9]|lpt[0-9])\z' -and $ids.Add($c.id) -and
              $c.role -is [string] -and $c.role -cmatch '\A[A-Za-z0-9_][A-Za-z0-9_-]{0,59}\z' -and
              $c.role -cne 'wang' -and $c.selection -is [string] -and $c.names -is [array] -and $c.names.Count -in (1..8) -and
              ($c.budget_ms -is [int] -or $c.budget_ms -is [long]) -and
              $c.budget_ms -ge 10000 -and $c.budget_ms -le 45000) 'Invalid case identity, role or budget'
        if ($c.mode -ceq 'stock-exact') {
            $identity='stock_matrix_zero_deadline_owns_exact_cli_before_execution'
            Need ($Spec.schema -ceq 'wang-windows-focused-matrix/2' -and $c.role -ceq 'typed_source_deadline' -and
                  $c.selection -ceq $identity -and $c.names.Count -eq 1 -and $c.names[0] -ceq $identity) 'Stock admission allows only the single reviewed exact selector'
        } elseif ($c.mode -ceq 'exact') {
            Need ($c.names.Count -eq 1 -and $c.names[0] -ceq $c.selection) 'Exact case must name one identical test'
        } elseif ($c.mode -ceq 'subgroup') {
            Need ($c.selection.Length -le 360 -and $c.selection -cmatch '\A[A-Za-z_][A-Za-z0-9_]*(?:::[A-Za-z_][A-Za-z0-9_]*)*(?:::)?\z') 'Invalid subgroup prefix'
        } else { throw 'Unsupported selector mode' }
        foreach ($name in $c.names) {
            Need ((IsName $name) -and $name.StartsWith($c.selection,[StringComparison]::Ordinal) -and
                  $seen.Add($c.role + '|' + $name)) 'Invalid or repeated exact test name'
            if ($c.role -ceq 'wang_host') { Need (ApprovedHostCase $c) 'Host is restricted to its reviewed pure exact selectors' }
            if ($c.role -ceq 'wang_embed') { Need (ApprovedEmbedCase $c) 'Embed is restricted to its reviewed pure exact selector' }
        }
    }
}

function ReadHeldJson($Held) {
    $raw = $Held.Bytes
    $o = [Text.Json.JsonDocumentOptions]::new()
    $o.MaxDepth = 32
    function Unique([Text.Json.JsonElement]$e) {
        if ($e.ValueKind -eq [Text.Json.JsonValueKind]::Object) {
            $names = [Collections.Generic.HashSet[string]]::new([StringComparer]::OrdinalIgnoreCase)
            foreach ($p in $e.EnumerateObject()) {
                Need ($names.Add($p.Name)) 'Duplicate or ambiguous JSON key'
                Unique $p.Value
            }
        } elseif ($e.ValueKind -eq [Text.Json.JsonValueKind]::Array) {
            foreach ($x in $e.EnumerateArray()) { Unique $x }
        }
    }
    $text = $utf8.GetString($raw)
    $json = [Text.Json.JsonDocument]::Parse($text, $o)
    try { Unique $json.RootElement } finally { $json.Dispose() }
    return ,(ConvertFrom-Json -InputObject $text -AsHashtable -Depth 32 -DateKind String)
}

function PlainDirectory([string]$Path) {
    Need ([IO.Path]::IsPathFullyQualified($Path) -and $Path -ceq [IO.Path]::GetFullPath($Path) -and $Path -cmatch '^[A-Za-z]:\\') 'Need canonical fixed-volume directory'
    $dir = Get-Item -LiteralPath $Path -Force
    Need ($dir -is [IO.DirectoryInfo] -and [IO.DriveInfo]::new($dir.Root.FullName).DriveType -eq [IO.DriveType]::Fixed) 'Wrong directory role'
    for ($at = $dir; $null -ne $at; $at = $at.Parent) {
        Need (!(($at.Attributes -band [IO.FileAttributes]::ReparsePoint))) 'Directory or ancestor is a reparse point'
    }
}
function NewDirectory([string]$Path) {
    PlainDirectory ([IO.Path]::GetDirectoryName($Path))
    Need (!(Test-Path -LiteralPath $Path)) "Fresh matrix scope already exists: $Path"
    [void][IO.Directory]::CreateDirectory($Path)
    PlainDirectory $Path
}


# This tracks the original directory object, not merely its pathname.
# The original handle does not request DELETE so it cannot interfere with a
# child's ordinary directory opens. Retirement opens the same object for
# DELETE and changes disposition through that very handle.
function Initialize-FocusedScratch {
    Need (!('WangFocusedScratch' -as [type])) 'Unexpected preloaded focused scratch helper'
    Add-Type -TypeDefinition @'
using System;
using System.ComponentModel;
using System.IO;
using System.Runtime.InteropServices;
using System.Text;
using Microsoft.Win32.SafeHandles;

internal static class FocusedScratchNative {
    [StructLayout(LayoutKind.Sequential)]
    internal struct Stamp { public uint Low, High; }
    [StructLayout(LayoutKind.Sequential)]
    internal struct Info {
        public uint Attributes;
        public Stamp Created, Accessed, Modified;
        public uint Volume, SizeHigh, SizeLow, Links, IdHigh, IdLow;
    }
    [StructLayout(LayoutKind.Sequential)]
    internal struct Disposition { public byte DeleteFile; }
    [DllImport("kernel32.dll", CharSet=CharSet.Unicode, ExactSpelling=true, SetLastError=true)]
    internal static extern bool CreateDirectoryW(string name, IntPtr security);
    [DllImport("kernel32.dll", CharSet=CharSet.Unicode, ExactSpelling=true, SetLastError=true)]
    internal static extern SafeFileHandle CreateFileW(string name, uint access, uint share, IntPtr security,
        uint disposition, uint flags, IntPtr template);
    [DllImport("kernel32.dll", ExactSpelling=true, SetLastError=true)]
    internal static extern bool GetFileInformationByHandle(SafeFileHandle file, out Info info);
    [DllImport("kernel32.dll", CharSet=CharSet.Unicode, ExactSpelling=true, SetLastError=true)]
    internal static extern uint GetFinalPathNameByHandleW(SafeFileHandle file, StringBuilder path, uint size, uint flags);
    [DllImport("kernel32.dll", ExactSpelling=true, SetLastError=true)]
    internal static extern bool SetFileInformationByHandle(SafeFileHandle file, int type, ref Disposition value, uint size);
}

public sealed class WangFocusedScratch : IDisposable {
    private readonly SafeFileHandle anchor;
    public string Path { get; }
    public string Identity { get; }

    private WangFocusedScratch(string path, SafeFileHandle handle) {
        Path=path; anchor=handle; Identity=ReadIdentity(handle,path);
    }

    public static WangFocusedScratch Create(string path) {
        if (!global::System.IO.Path.IsPathFullyQualified(path) || path.Length<7 || path[1]!=':' ||
            path[2]!='\\' || !String.Equals(global::System.IO.Path.GetFullPath(path),path,StringComparison.Ordinal))
            throw new IOException("Scratch directory requires an exact canonical local path.");
        if (!FocusedScratchNative.CreateDirectoryW(@"\\?\"+path,IntPtr.Zero))
            throw Error("Fresh private scratch directory was not allocated.");
        var handle=Open(path,false);
        try { return new WangFocusedScratch(path,handle); }
        catch { handle.Dispose(); throw; }
    }

    // A separately held owner for a caller that will hand off this handle.
    // Never construct this from an unverified or replaced pathname.
    public WangFocusedScratch HoldSame() {
        var handle=Open(Path,false);
        try {
            if(ReadIdentity(anchor,Path)!=Identity || ReadIdentity(handle,Path)!=Identity)
                throw new IOException("Private scratch identity changed before handle handoff.");
            return new WangFocusedScratch(Path,handle);
        } catch { handle.Dispose(); throw; }
    }

    private static IOException Error(string message) =>
        new IOException(message,new Win32Exception(Marshal.GetLastWin32Error()));

    private static SafeFileHandle Open(string path,bool delete) {
        const uint ReadAttributes=0x80, Delete=0x10000, ShareReadWriteDelete=7;
        const uint OpenExisting=3, OpenReparseAndDirectory=0x02200000;
        var h=FocusedScratchNative.CreateFileW(@"\\?\"+path,ReadAttributes|(delete?Delete:0),
            ShareReadWriteDelete,IntPtr.Zero,OpenExisting,OpenReparseAndDirectory,IntPtr.Zero);
        if (h.IsInvalid) { var error=Error("Could not hold exact private scratch."); h.Dispose(); throw error; }
        return h;
    }

    private static string ReadIdentity(SafeFileHandle handle,string path) {
        if (!FocusedScratchNative.GetFileInformationByHandle(handle,out var info))
            throw Error("Could not identify private scratch.");
        const uint Directory=0x10, ReparsePoint=0x400;
        if ((info.Attributes&(Directory|ReparsePoint))!=Directory || (info.IdHigh|info.IdLow)==0)
            throw new IOException("Private scratch is not an ordinary identified directory.");
        var finalPath=new StringBuilder(32768);
        uint n=FocusedScratchNative.GetFinalPathNameByHandleW(handle,finalPath,(uint)finalPath.Capacity,0);
        if (n==0 || n>=finalPath.Capacity || !String.Equals(finalPath.ToString(),@"\\?\"+path,StringComparison.Ordinal))
            throw new IOException("Private scratch path changed or is redirected.");
        return $"{info.Volume:X8}:{info.IdHigh:X8}{info.IdLow:X8}";
    }

    // Only the identified, empty directory itself may be removed. An entry
    // appearing after enumeration makes Windows reject empty disposition.
    public bool TryRemoveEmpty() {
        using var deletion=Open(Path,true);
        if (ReadIdentity(anchor,Path)!=Identity || ReadIdentity(deletion,Path)!=Identity)
            throw new IOException("Private scratch identity changed.");
        using(var entries=Directory.EnumerateFileSystemEntries(Path).GetEnumerator())
            if(entries.MoveNext()) return false;
        var flags=new FocusedScratchNative.Disposition{DeleteFile=1};
        if(!FocusedScratchNative.SetFileInformationByHandle(deletion,4,ref flags,1))
            throw Error("Exact empty private scratch removal refused.");
        return true;
    }

    public void Dispose() { anchor.Dispose(); }
}
'@
}

function Get-FocusedScratchDecision([bool]$LaunchAttempted, $Active, [bool]$HasProcess, [bool]$Reaped) {
    # Start can throw after creating a suspended root but before returning
    # it or enrolling it in this Job. Empty alone would not prove retirement.
    return (!$LaunchAttempted -or ($HasProcess -and $Reaped -and $null -ne $Active -and $Active -eq 0))
}

function Complete-FocusedScratch($Case, [bool]$Settled, [bool]$StockWitness) {
    $row=[ordered]@{
        schema='wang-windows-focused-scratch/1'; path=$Case.Local; identity=$null
        status='not_created'; settled=$Settled; logical_bytes_before=$null
        logical_bytes_after=$null; removed_directories=0; error=$null
    }
    if ($null -eq $Case.Scratch) {
        if (Test-Path -LiteralPath $Case.Local) { $row.status='retained_unowned' }
        else { $row.logical_bytes_before=0; $row.logical_bytes_after=0 }
        return $row
    }
    $row.identity=$Case.Scratch.Identity
    try {
        if (!$Settled) {
            $row.status='retained_unsettled'
        } else {
            PlainDirectory $Case.Local
            if ($Case.Scratch.TryRemoveEmpty()) {
                $row.status='removed_empty'
                $row.logical_bytes_before=0
                $row.logical_bytes_after=0
                $row.removed_directories=1
            } else {
                $row.status='retained_unexpected'
                if ($StockWitness) {
                    # This pre-existing stock mode has one controller-
                    # authenticated child witness. Keep it at its raw path.
                    $names=@([IO.Directory]::EnumerateFileSystemEntries($Case.Local) | Select-Object -First 2)
                    if ($names.Count -eq 1 -and $names[0] -ceq (Join-Path $Case.Local 'stock-child.json')) {
                        $row.status='retained_stock_witness'
                    }
                }
            }
        }
    } catch {
        $row.status='retained_error'
        $row.error=$_.Exception.Message
    } finally {
        $Case.Scratch.Dispose()
        $Case.Scratch=$null
    }
    if ($row.status -ceq 'removed_empty' -and (Test-Path -LiteralPath $Case.Local)) {
        $row.status='retained_error'
        $row.logical_bytes_after=$null
        $row.removed_directories=0
        $row.error='Owned disposal did not settle or the path reappeared.'
    }
    return $row
}

function NewBytes([string]$Path, [byte[]]$Bytes) {
    $s = [IO.File]::Open($Path, 'CreateNew', 'Write', 'None')
    try { $s.Write($Bytes, 0, $Bytes.Length) } finally { $s.Dispose() }
}
function NewJson([string]$Path, $Value) {
    NewBytes $Path ($utf8.GetBytes(($Value | ConvertTo-Json -Depth 20) + [char]10))
}
function HashBytes([byte[]]$Bytes) { [Convert]::ToHexString([Security.Cryptography.SHA256]::HashData($Bytes)) }
function CanonicalArtifactPath($Path) {
    Need ($Path -is [string] -and $Path -cmatch '^[A-Za-z]:[\\/]' -and
          [IO.Path]::IsPathFullyQualified($Path) -and !$Path.Substring(2).Contains(':')) 'Artifact location must be an absolute Windows local path'
    # Cargo and producer receipts may spell a separator differently. A path
    # that needs any normalization other than separator spelling is rejected.
    $full = [IO.Path]::GetFullPath($Path)
    Need ($full -ceq $Path.Replace('/', '\')) 'Artifact path has a noncanonical segment'
    return $full
}
function ApprovedHostCase($Case) {
    $names = @(
        'hosted_archive_policy_tests::native_host_checked_archive_replacement_retains_and_rolls_back_its_ceiling',
        'hosted_archive_policy_tests::native_host_c_once_accepts_an_ordinary_checked_scalar_archive'
    )
    $Case.mode -ceq 'exact' -and $Case.names.Count -eq 1 -and $names -ccontains $Case.names[0]
}
function ApprovedEmbedCase($Case) {
    $Case.mode -ceq 'exact' -and $Case.names.Count -eq 1 -and
        $Case.names[0] -ceq 'ffi::sized_input_tests::sized_inputs_keep_legacy_empty_and_validate_representable_layout'
}
function CompositeFfiCrateTypes($Types) {
    $Types -is [array] -and $Types.Count -eq 3 -and
        (@($Types | Sort-Object -CaseSensitive) -join '|') -ceq 'cdylib|rlib|staticlib'
}
function FocusedArtifactKind($Event, $Role, $Dependency, $Case) {
    if ($Case.role -ceq 'wang_host') {
        $approved=ApprovedHostCase $Case
        $label='Host'; $crate='wang-host'; $fixture='crates/wang-host/src/hosted_archive_policy_tests.rs'
    } elseif ($Case.role -ceq 'wang_embed') {
        $approved=ApprovedEmbedCase $Case
        $label='Embed'; $crate='wang-embed'; $fixture='crates/wang-embed/src/ffi.rs'
    } else { return ($Event.target.kind -join '|') -ceq $Role.role_kind }
    Need ($approved -and $Role.role_kind -ceq 'lib' -and
          (CompositeFfiCrateTypes $Event.target.kind) -and (CompositeFfiCrateTypes $Event.target.crate_types) -and
          @($Event.features).Count -eq 0) "$label libtest requires the exact approved in-process composite target"
    $root = [IO.Path]::GetDirectoryName($PSScriptRoot)
    $source="crates/$crate/src/lib.rs"
    Need ((CanonicalArtifactPath $Event.manifest_path) -ceq (Join-Path $root "crates\$crate\Cargo.toml") -and
          (CanonicalArtifactPath $Event.target.src_path) -ceq (Join-Path $root $source.Replace('/', '\')) -and
          $Role.exe.source -ceq $source -and $Role.dependency.source -ceq $source -and
          $Role.dep_edges -ccontains $source -and $Role.dep_edges -ccontains $fixture) "$label artifact is not the approved manifest/source/direct dependency"
    Need ($Dependency.Length -gt 0 -and $Dependency.Length -le 262144) "$label direct dependency outside bounded read"
    $raw=[byte[]]::new([int]$Dependency.Length)
    $Dependency.Stream.Position=0
    try { $Dependency.Stream.ReadExactly($raw) } finally { $Dependency.Stream.Position=0 }
    $known = CanonicalArtifactPath $Role.dependency.path
    $rows = @(
        foreach ($line in $utf8.GetString($raw).Split([char]10)) {
            $i=$line.IndexOf(': ', [StringComparison]::Ordinal)
            if ($i -le 0) { continue }
            $left=$line.Substring(0,$i)
            if ($left -cmatch '^[A-Za-z]:[\\/]' -and (CanonicalArtifactPath $left) -ceq $known) {
                $line.Substring($i+2).TrimEnd([char]13)
            }
        }
    )
    Need ($rows.Count -eq 1) "$label direct dependency lacks the exact measured output row"
    $edges=@($rows[0].Split(' ',[StringSplitOptions]::RemoveEmptyEntries) | ForEach-Object {$_.Replace('\','/')})
    Need ($edges -ccontains $source -and $edges -ccontains $fixture) "$label direct dependency is missing the approved fixture source"
    if ($Case.role -ceq 'wang_embed') {
        foreach ($changed in 'crates/wang-embed/src/abi.rs','crates/wang-embed/src/values.rs') {
            Need ($Role.dep_edges -ccontains $changed -and $edges -ccontains $changed) "Embed direct dependency is missing affected source $changed"
        }
    }
    return $true
}
function AssertLibtest([byte[]]$Out, [byte[]]$Err, [string[]]$Names) {
    Need ($Err.Length -eq 0) 'Expected exact empty libtest stderr'
    $text = $utf8.GetString($Out).Replace(([string][char]13 + [char]10), [string][char]10)
    Need (!$text.Contains([char]13)) 'Malformed libtest newline'
    $lines = @($text.Split([char]10) | Where-Object { $_ -cne '' })
    Need ($lines.Count -eq $Names.Count + 2 -and $lines[0] -ceq "running $($Names.Count) $(if($Names.Count -eq 1){'test'}else{'tests'})" -and
          $lines[-1] -cmatch ("\Atest result: ok\. "+$Names.Count+" passed; 0 failed; 0 ignored; 0 measured; [0-9]+ filtered out; finished in [0-9]+(?:\.[0-9]+)?s\z")) 'Wrong exact libtest result count'
    $actual = [Collections.Generic.HashSet[string]]::new([StringComparer]::Ordinal)
    foreach ($line in @($lines[1..$Names.Count])) {
        $m = [regex]::Match($line, '\Atest (.+) \.\.\. ok\z')
        Need ($m.Success -and $actual.Add($m.Groups[1].Value)) 'Missing or duplicate named libtest pass'
    }
    Need ($actual.SetEquals($Names)) 'Did not run the exact approved libtest names'
}
function ReadStockRole($Compile, $Spec, $Harness, $ExactSelectorDependency) {
    $stock = RecordValue $Compile.products 'wang'
    Need ($null -ne $stock -and $stock.test_profile -eq $false -and $stock.fresh -eq $false) 'Missing exact ordinary measured stock role'
    foreach ($edge in 'crates/wang-cli/tests/typed_source_deadline.rs','crates/wang-cli/src/native_test/windows_job.rs') {
        Need ($Harness.dep_edges -ccontains $edge) 'Stock harness lacks the approved at-creation source closure'
    }
    $bound = CanonicalArtifactPath $stock.bound_path
    Need ((CanonicalArtifactPath $stock.exe.path) -ceq $bound -and
          (CanonicalArtifactPath $Harness.stock_binding) -ceq $bound) 'Stock role and integration do not bind the same canonical executable'
    $text = $utf8.GetString($ExactSelectorDependency.Bytes)
    $entries = [regex]::Matches($text, '(?m)^# env-dep:CARGO_BIN_EXE_wang=([^\r\n]+)\r?$')
    Need ($entries.Count -eq 1) 'Expected exactly one real Cargo stock binding env-dep'
    $escaped = $entries[0].Groups[1].Value
    Need (!$escaped.Replace('\\', '').Contains('\')) 'Invalid escaped stock binding in direct dependency file'
    Need ((CanonicalArtifactPath ($escaped.Replace('\\', '\'))) -ceq $bound) 'Direct test dependency did not bind the live stock executable'

    $frozen=PinFile (Join-Path $Spec.compile_bank 'wang.exe') $stock.exe.sha256
    $live=PinFile $bound $stock.exe.sha256
    $frozenDep=PinFile (Join-Path $Spec.compile_bank 'wang.d') $stock.dependency.sha256
    $liveDep=PinFile (CanonicalArtifactPath $stock.dependency.path) $stock.dependency.sha256
    $event=ReadHeldJson (PinFile (Join-Path $Spec.compile_bank 'wang.artifact.json') $stock.artifact_sha256 -ReadBytes)
    Need ($live.Length -eq $stock.exe.bytes -and $frozen.Length -eq $live.Length -and
          $liveDep.Length -eq $stock.dependency.bytes -and $frozenDep.Length -eq $liveDep.Length -and
          $event.reason -ceq 'compiler-artifact' -and $event.target.name -ceq 'wang' -and
          ($event.target.kind -join '|') -ceq 'bin' -and $event.profile.test -eq $false -and $event.fresh -eq $false -and
          @($event.features).Count -eq 0 -and (CanonicalArtifactPath $event.executable) -ceq $bound) 'Stock files or authenticated ordinary artifact event do not agree'
    return [pscustomobject]@{Image=$live; Frozen=$frozen; Dependency=$liveDep; EventSha=$stock.artifact_sha256}
}
function ReadStockWitness($Case, $ParentExitUtc) {
    $path = Join-Path $Case.SI.WorkingDirectory 'stock-child.json'
    PlainDirectory $Case.SI.WorkingDirectory
    $f = Get-Item -LiteralPath $path -Force
    Need ($f -is [IO.FileInfo] -and !($f.Attributes -band [IO.FileAttributes]::ReparsePoint)) 'Missing ordinary stock child witness'
    $h = [IO.File]::Open($path,'Open','Read','Read')
    try {
        Need ($h.Length -gt 0 -and $h.Length -le 8192) 'Stock child witness exceeds its byte envelope'
        $bytes = [byte[]]::new([int]$h.Length); $h.ReadExactly($bytes)
    } finally { $h.Dispose() }
    $j = ReadHeldJson ([pscustomobject]@{Bytes=$bytes})
    ExactKeys $j @('schema','pid','birth_filetime','image','exit','before_execution','active_process_limit',
        'stdout_eof','stderr_eof','active_final','forced','stdout_sha256','stderr_sha256') 'stock child witness'
    Need ($j.schema -ceq 'wang-focused-matrix-stock-child/1' -and (IsJsonInteger $j.pid) -and
          $j.pid -gt 0 -and $j.pid -ne $Case.Process.Id -and (IsJsonInteger $j.birth_filetime) -and
          (CanonicalArtifactPath $j.image) -ceq $Case.Role.Stock.Image.Path -and
          (IsJsonInteger $j.exit) -and $j.exit -eq 0 -and $j.before_execution -is [bool] -and $j.before_execution -and
          (IsJsonInteger $j.active_process_limit) -and $j.active_process_limit -eq 1 -and
          $j.stdout_eof -is [bool] -and $j.stdout_eof -and $j.stderr_eof -is [bool] -and $j.stderr_eof -and
          (IsJsonInteger $j.active_final) -and $j.active_final -eq 0 -and $j.forced -is [bool] -and !$j.forced -and
          $j.stdout_sha256 -ceq (HashBytes ([byte[]]@(48,10))) -and $j.stderr_sha256 -ceq (HashBytes ([byte[]]::new(0)))) 'Wrong actual stock child identity, output or natural owned retirement'
    $culture=[Globalization.CultureInfo]::InvariantCulture
    Need ($j.birth_filetime -ge [DateTimeOffset]::Parse($Case.ResumeRequested,$culture).UtcDateTime.ToFileTimeUtc() -and
          $j.birth_filetime -lt [DateTimeOffset]::Parse($ParentExitUtc,$culture).UtcDateTime.ToFileTimeUtc()) 'Stock child birth is outside parent execution'
    return [ordered]@{witness_sha256=(HashBytes $bytes);bound_stock_sha256=$Case.Role.Stock.Image.Sha256;stock_direct_dependency_sha256=$Case.Role.Stock.Dependency.Sha256;
        stock_artifact_event_sha256=$Case.Role.Stock.EventSha;owned_child_count=1;child=$j}
}

if (!$IsWindows -or [Runtime.InteropServices.RuntimeInformation]::ProcessArchitecture -ne 'X64') { throw 'Windows x64 is required' }
Import-Module (Join-Path $PSScriptRoot 'lib/windows-job-evidence.psm1')
$held = [Collections.Generic.List[object]]::new()
function PinFile([string]$Path, [string]$Sha, [switch]$ReadBytes) {
    Need (IsHash $Sha) 'Missing exact physical artifact pin'
    $file = Open-WangHeldFile -Path $Path -Sha256 $Sha -ReadBytes:$ReadBytes
    $held.Add($file)
    return $file
}
try {
    $spec = ReadHeldJson (PinFile $Plan $PlanSha256 -ReadBytes)
    CheckMatrixPlan $spec
    $heavy=@($spec.cases | Where-Object {$_.mode -ceq 'stock-exact'}).Count
    Need ($heavy -le $HeavySlots) 'No reserved heavy slot for the selected stock case'
    PlainDirectory $spec.compile_bank
    $compile = ReadHeldJson (PinFile (Join-Path $spec.compile_bank 'receipt.json') $spec.compile_sha256 -ReadBytes)
    Need ($compile.schema -cmatch '\A(?:stock-)?w[0-9]+-[a-z0-9-]+-no-run/1\z' -and
          $compile.source -ceq $spec.source -and $compile.tree -ceq $spec.tree -and
          $compile.no_test_launched -eq $true -and $compile.no_program_started -eq $true) 'Wrong original compile custody'
    $compileJob = ReadHeldJson (PinFile (Join-Path $spec.compile_bank 'build.job.json') $compile.job_sha256 -ReadBytes)
    Need ($compileJob.before_execution -eq $true -and $compileJob.exit -eq 0 -and $compileJob.reaped -eq $true -and
          $compileJob.stdout_eof -eq $true -and $compileJob.stderr_eof -eq $true -and $compileJob.active -eq 0 -and
          $compileJob.pid -eq $compile.job.pid -and $compileJob.pid -gt 0 -and
          !$compileJob.error -and !$compileJob.cleanup_error -and
          $compileJob.failure_cleanup_forced -eq $false -and
          ($compileJob.natural -eq $true -or ($compileJob.accepted_known_ancillary -eq $true -and $compileJob.ancillary_pid -gt 0)) -and
          $compileJob.argv[0] -ceq 'test' -and $compileJob.argv -ccontains '--no-run') 'Unqualified physical compile Job'
    Need ($compileJob.stdout -ceq $compile.cargo_stdout_sha256 -and $compileJob.stderr -ceq $compile.cargo_stderr_sha256) 'Original Cargo stream custody mismatch'
    [void](PinFile (Join-Path $spec.compile_bank 'build.out') $compileJob.stdout)
    [void](PinFile (Join-Path $spec.compile_bank 'build.err') $compileJob.stderr)
    foreach ($p in $spec.runtime_inputs.Keys) { [void](PinFile $p $spec.runtime_inputs[$p]) }

    $roles = [Collections.Generic.Dictionary[string,object]]::new([StringComparer]::Ordinal)
    foreach ($case in $spec.cases) {
        $roster = RecordValue $compile.selectors $case.role
        Need ($roster -is [array] -and $roster.Count -gt 0) 'No compile-pinned selector roster for role'
        $admitted = [Collections.Generic.HashSet[string]]::new([StringComparer]::Ordinal)
        foreach ($name in $roster) { Need ((IsName $name) -and $admitted.Add($name)) 'Invalid compile selector roster' }
        foreach ($name in $case.names) { Need ($admitted.Contains($name)) 'Selected case was not compile-pinned' }
        if ($case.mode -ceq 'subgroup') {
            $selected = @($roster | Where-Object { $_.StartsWith($case.selection, [StringComparison]::Ordinal) })
            Need ($selected.Count -eq $case.names.Count) 'Subgroup does not bind the full approved exact-name roster'
        }
        $stockCase=$case.mode -ceq 'stock-exact'
        $r = RecordValue $compile.products $case.role
        $binding=RecordValue $r 'stock_binding'
        Need (($stockCase -and $binding -is [string]) -or (!$stockCase -and $null -eq $binding)) 'Wrong stock mode for the exact frozen role'
        if ($roles.ContainsKey($case.role)) { continue }

        Need ($null -ne $r -and $r.test_profile -eq $true -and $r.role_kind -cin @('test','lib') -and
              $r.fresh -eq $false -and
              $r.exe.unit -ceq $case.role -and $r.dependency.unit -ceq $case.role) 'Expected a newly measured ordinary libtest role'
        $exe = PinFile (Join-Path $spec.compile_bank ($case.role + '.exe')) $r.exe.sha256
        $dependency = PinFile (Join-Path $spec.compile_bank ($case.role + '.d')) $r.dependency.sha256 -ReadBytes:$stockCase
        $event = ReadHeldJson (PinFile (Join-Path $spec.compile_bank ($case.role + '.artifact.json')) $r.artifact_sha256 -ReadBytes)
        Need ($exe.Length -eq $r.exe.bytes -and $dependency.Length -eq $r.dependency.bytes -and
              $event.reason -ceq 'compiler-artifact' -and $event.target.name -ceq $case.role -and
              (FocusedArtifactKind $event $r $dependency $case) -and $event.profile.test -eq $true -and
              (CanonicalArtifactPath $event.executable) -ceq (CanonicalArtifactPath $r.exe.path) -and $event.fresh -eq $false) 'Frozen actual role, direct dependency and event do not agree'
        $stockBinding=$null
        if ($stockCase) { $stockBinding=ReadStockRole $compile $spec $r $dependency }
        $roles.Add($case.role, [pscustomobject]@{Image=$exe; Dependency=$dependency; EventSha=$r.artifact_sha256; Stock=$stockBinding})
    }
    if (!$Execute) {
        "Focused matrix inputs passed for $($spec.source); no tests launched."
        return
    }

    $OutputDirectory = [IO.Path]::GetFullPath($OutputDirectory)
    Need ($OutputDirectory -ine $spec.compile_bank -and !$OutputDirectory.StartsWith($spec.compile_bank+'\',[StringComparison]::OrdinalIgnoreCase) -and
          !$spec.compile_bank.StartsWith($OutputDirectory+'\',[StringComparison]::OrdinalIgnoreCase)) 'Output and frozen compile bank must be disjoint'
    $producer = Join-Path $PSScriptRoot 'verify-windows-resumable-tasks.ps1'
    $tokens=$null; $parseErrors=$null
    # Only these trusted tracked helper definitions; never the existing broad harness entry point.
    $ast = [Management.Automation.Language.Parser]::ParseFile($producer, [ref]$tokens, [ref]$parseErrors)
    Need (@($parseErrors).Count -eq 0 -and !('WangResumableJob' -as [type])) 'Wrong initial process helper state'
    foreach ($name in 'Initialize-ResumableJob','Get-ResumableLaunchMode') {
        $defs=@($ast.EndBlock.Statements | Where-Object {
            $_ -is [Management.Automation.Language.FunctionDefinitionAst] -and $_.Name -ceq $name
        })
        Need ($defs.Count -eq 1) "Missing exact process helper $name"
        . ([scriptblock]::Create($defs[0].Extent.Text))
    }
    Need ((Get-ResumableLaunchMode) -ceq 'BeforeExecution') 'BeforeExecution capability required'
    Initialize-ResumableJob
    Initialize-FocusedScratch
    NewDirectory $OutputDirectory
    $rootClock = [Diagnostics.Stopwatch]::StartNew()
    $results = [Collections.Generic.List[object]]::new()
    $waves = [Collections.Generic.List[object]]::new()
    $scope = [Collections.Generic.List[object]]::new()
    $fatal = $null

    function UtcNow { [DateTime]::UtcNow.ToString('o',[Globalization.CultureInfo]::InvariantCulture) }
    function PrepareCase($Case) {
        $dir = Join-Path $OutputDirectory ('case-' + $Case.id)
        NewDirectory $dir
        $local = Join-Path $dir 'private'
        $role = $roles[$Case.role]
        $argv = @('--exact','--test-threads=1','--format','pretty') + @($Case.names)
        # Register before attempting private creation, so a partially
        # prepared scope is still accounted for by the common finalizer.
        $c=[pscustomobject]@{
            Spec=$Case; Dir=$dir; Local=$local; Role=$role; SI=$null; Argv=$argv
            Scratch=$null; ScratchReceipt=$null; LaunchAttempted=$false
            Job=$null; Process=$null; BeforeExecution=$false; Birth=$null
            Out=$null; Err=$null; OutTask=$null; ErrTask=$null; ResumeRequested=$null; Resume=$null
            ResumeMs=$null; Deadline=$null; ActiveAtExit=$null; StopMs=$null; StopError=$null; Failure=$null; Finished=$false
        }
        $scope.Add($c)
        PlainDirectory $dir
        $c.Scratch=[WangFocusedScratch]::Create($local)
        PlainDirectory $local
        $si = [Diagnostics.ProcessStartInfo]::new($role.Image.Path)
        $si.WorkingDirectory=$local; $si.UseShellExecute=$false; $si.CreateNoWindow=$true; $si.StartSuspended=$true
        if ($si.PSObject.Properties['KillOnParentExit']) { $si.KillOnParentExit=$true }
        $si.RedirectStandardInput=$true; $si.RedirectStandardOutput=$true; $si.RedirectStandardError=$true
        foreach ($arg in $argv) { $si.ArgumentList.Add($arg) }
        $si.Environment.Clear()
        $win=[Environment]::GetFolderPath('Windows')
        $si.Environment['SYSTEMROOT']=$win; $si.Environment['WINDIR']=$win
        $si.Environment['SYSTEMDRIVE']=[IO.Path]::GetPathRoot($win).TrimEnd('\')
        $si.Environment['PATH']=''
        foreach ($key in @('TEMP','TMP','HOME','USERPROFILE','LOCALAPPDATA','APPDATA')) { $si.Environment[$key]=$local }
        if ($null -ne $role.Stock) { $si.Environment['WANG_FOCUSED_MATRIX_STOCK_RECEIPT_DIR']=$local }
        $c.SI=$si
        return $c
    }

    function EnrollCase($c) {
        $c.Job=[WangResumableJob]::new()
        Need ($c.Job.Active -eq 0) 'Job must be empty before enrollment'
        $c.LaunchAttempted=$true
        $c.Process=$c.Job.Start($c.SI)
        $c.Birth=$c.Process.StartTime.ToUniversalTime().ToString('o',[Globalization.CultureInfo]::InvariantCulture)
        Need ($c.Job.Contains($c.Process) -and $c.Job.Active -eq 1 -and
              [WangResumableJob]::Image($c.Process.SafeHandle) -ieq $c.Role.Image.Path) 'Suspended root not in the exact held role Job'
        $c.BeforeExecution=$true
        $c.Process.StandardInput.Close()
        $c.Out=[WangEvidencePipe]::new($c.Process.StandardOutput.BaseStream)
        $c.Err=[WangEvidencePipe]::new($c.Process.StandardError.BaseStream)
        $c.OutTask=$c.Out.CopyToAsync([IO.Stream]::Null)
        $c.ErrTask=$c.Err.CopyToAsync([IO.Stream]::Null)
        NewJson (Join-Path $c.Dir 'enrolled.json') ([ordered]@{
            pid=$c.Process.Id; birth_utc=$c.Birth; image_sha256=$c.Role.Image.Sha256; before_execution=$true
            active=1; both_pumps_started=$true; argv=$c.Argv
        })
    }

    function RequestCaseStop($c, [string]$Reason) {
        if (!$c.Failure) { $c.Failure=$Reason }
        if ($null -eq $c.StopMs) {
            $c.StopMs=$rootClock.ElapsedMilliseconds
            try { if ($c.Job -and $c.Job.Active -ne 0) { $c.Job.RequestStop() } }
            catch { $c.StopError=$_.Exception.Message }
        }
    }
    function RecordCaseScratch($c, $Active, [bool]$Reaped, [bool]$StockWitness) {
        if ($null -eq $c.ScratchReceipt) {
            $settled=Get-FocusedScratchDecision $c.LaunchAttempted $Active ($null -ne $c.Process) $Reaped
            $c.ScratchReceipt=Complete-FocusedScratch $c $settled $StockWitness
            NewJson (Join-Path $c.Dir 'scratch.json') $c.ScratchReceipt
        }
    }
    function FinishCase($c) {
        $pidValue=$null; $exit=$null; $osExit=$null; $active=$null; $reaped=$false; $forced=$null -ne $c.StopMs
        $outBytes=$null; $errBytes=$null
        try {
            if ($c.Job) { $active=$c.Job.Active }
            if ($c.Process) {
                $pidValue=$c.Process.Id
                if ($c.Process.HasExited -and $c.Process.WaitForExit(0)) {
                    $reaped=$true; $exit=$c.Process.ExitCode
                    $osExit=$c.Process.ExitTime.ToUniversalTime().ToString('o',[Globalization.CultureInfo]::InvariantCulture)
                }
            }
            if ($c.OutTask -and $c.OutTask.IsCompleted) { $outBytes=$c.Out.ObservedBytes() }
            if ($c.ErrTask -and $c.ErrTask.IsCompleted) { $errBytes=$c.Err.ObservedBytes() }
            $outEOF=$null -ne $c.Out -and $null -ne $c.OutTask -and $c.Out.Eof -and $c.OutTask.IsCompletedSuccessfully
            $errEOF=$null -ne $c.Err -and $null -ne $c.ErrTask -and $c.Err.Eof -and $c.ErrTask.IsCompletedSuccessfully
            $natural=$c.BeforeExecution -and $null -ne $c.Resume -and !$forced -and $reaped -and
                     $outEOF -and $errEOF -and $active -eq 0 -and !$c.StopError
            $outSHA=$null; $errSHA=$null; $job=$null; $stockChild=$null
            if ($null -ne $outBytes) { NewBytes (Join-Path $c.Dir 'stdout.raw') $outBytes; $outSHA=HashBytes $outBytes }
            if ($null -ne $errBytes) { NewBytes (Join-Path $c.Dir 'stderr.raw') $errBytes; $errSHA=HashBytes $errBytes }
            if ($natural) {
                $job=[ordered]@{
                    schema='wang-windows-job-evidence/1'; stage=$c.Spec.id; pid=$pidValue; created_utc=$c.Birth
                    image_sha256=$c.Role.Image.Sha256; before_execution=$true; exit=$exit; reaped=$true
                    stdout_eof=$true; stderr_eof=$true; stdout_sha256=$outSHA; stderr_sha256=$errSHA
                    active_at_exit=$c.ActiveAtExit; active_before_cleanup=0; active_final=0; forced=$false; held_helper=$null
                }
                $typed = Read-WangJobEvidence -Bytes ($utf8.GetBytes(($job | ConvertTo-Json -Compress))) -ExpectedStage $c.Spec.id -ExpectedImageSha256 $c.Role.Image.Sha256 -ExpectedExit $exit
                Need ($typed.Classification -ceq 'Natural') 'Wrong app custody class'
            }
            if (!$c.Failure) {
                try {
                    Need ($natural -and $exit -eq 0) 'App failed or Job/EOF did not retire naturally'
                    AssertLibtest $outBytes $errBytes $c.Spec.names
                    if ($null -ne $c.Role.Stock) { $stockChild=ReadStockWitness $c $osExit }
                } catch { $c.Failure=$_.Exception.Message }
            }
            RecordCaseScratch $c $active $reaped ($null -ne $stockChild)
            if (!$c.Failure -and $c.ScratchReceipt.status -cnotin @('not_created','removed_empty','retained_stock_witness')) {
                $c.Failure="Private scratch retirement incomplete: $($c.ScratchReceipt.status)"
            }
            $row=[ordered]@{
                id=$c.Spec.id; role=$c.Spec.role; selector_mode=$c.Spec.mode; selector=$c.Spec.selection; expected_names=$c.Spec.names
                executable_sha256=$c.Role.Image.Sha256; direct_dependency_sha256=$c.Role.Dependency.Sha256; artifact_event_sha256=$c.Role.EventSha
                argv=$c.Argv; pid=$pidValue; born_utc=$c.Birth; before_execution=$c.BeforeExecution; resume_requested_utc=$c.ResumeRequested
                resumed_utc=$c.Resume; resumed_elapsed_ms=$c.ResumeMs; actual_exit_utc=$osExit; actual_exit=$exit
                budget_ms=$c.Spec.budget_ms; observed_elapsed_ms=$rootClock.ElapsedMilliseconds; stdout_eof=$outEOF; stderr_eof=$errEOF
                stdout_sha256=$outSHA; stderr_sha256=$errSHA; reaped=$reaped; active=$active; forced=$forced; natural=$natural
                stop_error=$c.StopError; failure=$c.Failure; passed=$natural -and !$c.Failure; job=$job; stock_child=$stockChild; scratch=$c.ScratchReceipt
            }
            NewJson (Join-Path $c.Dir 'receipt.json') $row
            $results.Add($row)
        } finally {
            $c.Finished=$true
            try {
                # A raw/evidence write may itself have failed. Still attempt
                # retirement only on the same already observed Job state.
                try { RecordCaseScratch $c $active $reaped $false }
                catch { Write-Warning "Could not record private scratch disposition for $($c.Spec.id): $($_.Exception.Message)" }
            } finally {
                if ($c.Scratch) { $c.Scratch.Dispose(); $c.Scratch=$null }
                if ($c.Job) { $c.Job.Dispose() }
                if ($c.Process) { $c.Process.Dispose() }
                if ($c.Out) { $c.Out.Dispose() }
                if ($c.Err) { $c.Err.Dispose() }
            }
        }
    }

    function PeakObservedRoots($Wave) {
        # If the same original roots are alive in both passes there was a shared
        # interval between those passes. Do not count suspended roots or infer
        # descendants from cumulative Job accounting.
        $first=@($Wave | Where-Object { !$_.Finished -and $null -ne $_.Resume -and !$_.Process.HasExited })
        return @($first | Where-Object { !$_.Process.HasExited }).Count
    }

    try {
        for ($offset=0; $offset -lt $spec.cases.Count; $offset+=$Parallel) {
            $limit=[Math]::Min($offset+$Parallel,$spec.cases.Count)
            $wave=[Collections.Generic.List[object]]::new()
            for ($n=$offset; $n -lt $limit; $n++) {
                $case = PrepareCase $spec.cases[$n]
                $wave.Add($case)
            }
            $preparing = $true; $peak = 0
            $startBatch = $rootClock.ElapsedMilliseconds
            try {
                foreach ($c in $wave) { EnrollCase $c }
                $preparing = $false
                # Shared start barrier: no test has been resumed until all Jobs
                # in this wave are enrolled and draining both physical streams.
                foreach ($c in $wave) {
                    Need ($rootClock.ElapsedMilliseconds -lt ($startBatch + $c.Spec.budget_ms)) 'Admission already consumed case deadline'
                }
                foreach ($c in $wave) {
                    $c.Deadline=$startBatch+$c.Spec.budget_ms
                    $c.ResumeRequested=UtcNow
                    $c.Process.SafeHandle.Resume()
                    $c.Resume=UtcNow
                    $c.ResumeMs=$rootClock.ElapsedMilliseconds
                }
            } catch {
                $fatal=$_.Exception.Message
                foreach ($c in $wave) { RequestCaseStop $c $(if($preparing){'Wave failed before shared resume'}else{'Wave resume failed'}) }
            }

            while (@($wave | Where-Object { !$_.Finished }).Count) {
                $peak = [Math]::Max($peak,(PeakObservedRoots $wave))
                foreach ($c in $wave) {
                    if ($c.Finished) { continue }
                    if (!$c.Process) { FinishCase $c; continue }
                    $now=$rootClock.ElapsedMilliseconds
                    if ($c.Process.HasExited -and $null -eq $c.ActiveAtExit) { $c.ActiveAtExit=$c.Job.Active }
                    if ($null -eq $c.StopMs) {
                        if ($now -ge $c.Deadline) { RequestCaseStop $c 'Case exceeded its absolute deadline' }
                        elseif ($c.OutTask.IsFaulted -or $c.ErrTask.IsFaulted) {
                            RequestCaseStop $c 'Bounded raw stream pump failed or exceeded 64 KiB'
                        }
                    }
                    $settled=$c.Process.HasExited -and (!$c.OutTask -or $c.OutTask.IsCompleted) -and
                             (!$c.ErrTask -or $c.ErrTask.IsCompleted) -and $c.Job.Active -eq 0
                    if ($settled) { FinishCase $c }
                    elseif ($null -ne $c.StopMs -and $now-$c.StopMs -ge 3000) {
                        $fatal='Owned cleanup did not settle inside its bound; do not start another wave'
                        if (!$c.StopError) { $c.StopError=$fatal }
                        FinishCase $c
                    }
                }
                if (@($wave | Where-Object { !$_.Finished }).Count) { [Threading.Thread]::Sleep(5) }
            }
            $waves.Add([ordered]@{start_elapsed_ms=$startBatch; cases=@($wave | ForEach-Object {$_.Spec.id})
                peak_simultaneously_live_resumed_roots_observed=$peak})
            if (!$fatal -and @($wave | Where-Object {
                $null -ne $_.ScratchReceipt -and $_.ScratchReceipt.status -cnotin @('not_created','removed_empty','retained_stock_witness')
            }).Count) {
                $fatal='Private scratch retirement incomplete; do not start another wave'
            }
            if ($fatal) { break }
        }
    } catch { $fatal=$_.Exception.Message }
    finally {
        # An unexpected controller failure stops only its own unfinished jobs.
        # It must not replay any previously resumed case.
        foreach ($c in $scope) {
            if ($c.Finished) { continue }
            RequestCaseStop $c 'Controller stopped before acceptance'
            try { if ($c.Job) { $c.Job.Stop(3000) } } catch { $c.StopError=$_.Exception.Message }
            try { FinishCase $c } catch { if (!$fatal) { $fatal=$_.Exception.Message } }
        }
    }
    $failed=@($results | Where-Object { !$_.passed })
    NewJson (Join-Path $OutputDirectory 'matrix.json') ([ordered]@{
        schema='wang-windows-focused-results/1'; source=$spec.source; tree=$spec.tree; plan_sha256=$PlanSha256
        compile_sha256=$spec.compile_sha256; compile_job_sha256=$compile.job_sha256; planned=$spec.cases.Count
        max_parallel=$Parallel; reserved_heavy_slots=$HeavySlots; stock_cases=$heavy; waves=@($waves | ForEach-Object {$_}); results=@($results | ForEach-Object {$_}); fatal=$fatal
        no_compiler_started_by_controller=$true; no_implicit_test_discovery=$true
    })
    Need (!$fatal -and $failed.Count -eq 0 -and $results.Count -eq $spec.cases.Count) 'Focused matrix did not pass every approved case; receipts preserved'
    "Focused matrix passed $($results.Count) exact cases."
} finally {
    foreach ($h in $held) { $h.Stream.Dispose() }
}
