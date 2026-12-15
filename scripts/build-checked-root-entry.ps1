#requires -Version 7.4
# Requires Windows x64, PowerShell 7.4 or later, and separately reviewed x64 MSVC tools.
# This script produces two unapproved raw COFF objects. It never provisions them.
[CmdletBinding()]
param(
    [Parameter(Mandatory)][string]$ReviewFile,
    [Parameter(Mandatory)][ValidatePattern('^[0-9a-fA-F]{64}$')][string]$ReviewSha256,
    [Parameter(Mandatory)][string]$OutputDirectory
)
Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'
if (!$IsWindows -or [Runtime.InteropServices.RuntimeInformation]::ProcessArchitecture -ne 'X64' -or
    [Runtime.InteropServices.RuntimeInformation]::OSArchitecture -ne 'X64') {
    throw 'Checked ENTRY production requires x64 PowerShell 7.4 or later on Windows.'
}
$utf8 = [Text.UTF8Encoding]::new($false, $true)
$prefix = 'wang_fs_root_input_v1_'
$clFlags = @('/nologo', '/O2', '/Gy', '/Gw', '/GS-', '/Zl', '/Brepro', '/TC',
    '/DWANG_FREESTANDING', '/c', '/DWANG_FS_ROOT_ENTRY_V1=1')
$markerFlag = '/DWANG_FS_ROOT_INPUT_MARKER='
$entryFiles = @(
    'runtime.c', 'fs_root/kernel.inc', 'deadline_queue.inc',
    'fs_root/types.inc', 'fs_root/executor.inc', 'fs_root/graph.inc',
    'fs_root/turn.inc', 'fs_root/service.inc', 'fs_root_authority.inc',
    'fs_root/exit.inc', 'fs_root/terminal.inc', 'fs_root/invoke.inc',
    'fs_root/receiver.inc', 'fs_root/entry.inc', 'fs_root/deadline.inc',
    'clock_us.h', 'plugin_windows.inc', 'fs_root/startup.inc'
)
$files = @($entryFiles) + @('chkstk.asm')
$scriptPath = [IO.Path]::GetFullPath($PSCommandPath)
$repo = [IO.Path]::GetFullPath((Join-Path $PSScriptRoot '..'))
$source = Join-Path $repo 'crates\wang-aot\src'
$roleNames = @('cl.exe', 'ml64.exe', 'c1.dll', 'c2.dll')
$holds = [Collections.Generic.List[IDisposable]]::new()

function Hex([byte[]]$data) {
    [Convert]::ToHexString([Security.Cryptography.SHA256]::HashData($data)).ToLowerInvariant()
}
function Require-Hex([string]$value) {
    if ($value -cnotmatch '^[0-9a-f]{64}$' -or $value -ceq ('0' * 64)) { throw 'Invalid reviewed SHA-256.' }
}
function Literal([string]$p) {
    if (!$p -or $p -match '[\x00-\x1f*"<>|?]' -or $p -notmatch '^[A-Za-z]:\\' -or
        $p.IndexOf(':', [Math]::Min(2, $p.Length)) -ge 0 -or [IO.Path]::GetFullPath($p) -cne $p) {
        throw 'An exact, canonical local drive path is required.'
    }
    $n = Get-Item -LiteralPath $p -Force
    if ($n.FullName -cne $p) { throw 'Noncanonical path spelling.' }
    while ($n) {
        if ($n.Attributes -band [IO.FileAttributes]::ReparsePoint) {
            throw 'Reparse points are not eligible.'
        }
        if ($n -is [IO.DirectoryInfo]) { $n = $n.Parent } else { $n = $n.Directory }
    }
}
function Windows-SystemDirectory {
    # Only the Windows special-folder API has a casing exception. It may
    # return an uppercase spelling for the same physical FileSystem directory.
    $reported = [Environment]::GetFolderPath([Environment+SpecialFolder]::Windows)
    if (!$reported -or $reported -notmatch '^[A-Za-z]:\\') {
        throw 'Windows system directory is not an absolute drive path.'
    }
    $item = Get-Item -LiteralPath $reported -Force
    if ($item -isnot [IO.DirectoryInfo] -or $item.PSProvider.Name -cne 'FileSystem' -or
        ![string]::Equals($reported, $item.FullName, [StringComparison]::OrdinalIgnoreCase)) {
        throw 'Windows system directory does not match a physical FileSystem directory.'
    }
    $canonical = $item.FullName
    Literal $canonical
    if ([IO.DriveInfo]::new([IO.Path]::GetPathRoot($canonical)).DriveType -ne [IO.DriveType]::Fixed) {
        throw 'Windows system directory is not on a fixed local drive.'
    }
    $canonical
}
function Fields($table, [string[]]$expected) {
    if ($table -isnot [Collections.IDictionary] -or $table.Count -ne $expected.Count -or
        @($expected | Where-Object { $table.Keys -cnotcontains $_ }).Count) {
        throw 'Unexpected reviewed fields.'
    }
}
function File-Lock([string]$path, [string]$pin) {
    Require-Hex $pin
    Literal $path
    if ((Get-Item -LiteralPath $path -Force) -isnot [IO.FileInfo]) { throw 'Expected a regular file.' }
    $stream = [IO.File]::Open($path, 'Open', 'Read', 'Read')
    try {
        $used = [EntryProducerWin]::FileIdentity($stream.SafeFileHandle)
        if ($used -ine ('\\?\' + $path) -or $stream.Length -lt 1 -or
            [Convert]::ToHexString([Security.Cryptography.SHA256]::HashData($stream)).ToLowerInvariant() -cne $pin) {
            throw 'Reviewed file identity or bytes differ.'
        }
        $stream.Position = 0
        $holds.Add($stream)
        $stream
        $stream = $null
    } finally {
        if ($stream) { $stream.Dispose() }
    }
}
function Slurp([IO.FileStream]$file, [int]$limit) {
    if ($file.Length -lt 1 -or $file.Length -gt $limit) { throw 'Input is outside the size envelope.' }
    $buffer = [byte[]]::new([int]$file.Length)
    $file.Position = 0
    $file.ReadExactly($buffer, 0, $buffer.Length)
    $file.Position = 0
    ,$buffer
}
function Put([string]$path, [byte[]]$bytes) {
    $s = [IO.File]::Open($path, 'CreateNew', 'Write', 'Read')
    try { $s.Write($bytes, 0, $bytes.Length); $s.Flush($true) } finally { $s.Dispose() }
}
function Hash-Field($digest, [byte[]]$data) {
    $digest.AppendData([BitConverter]::GetBytes([uint64]$data.Length))
    $digest.AppendData($data)
}
function Role-Object([string]$path, [string]$marker, [bool]$isEntry) {
    # Only a normal relocatable AMD64 COFF envelope. No edits to any table.
    Literal $path
    $h = [IO.File]::Open($path, 'Open', 'Read', 'Read')
    try {
        if ([EntryProducerWin]::FileIdentity($h.SafeFileHandle) -ine ('\\?\' + $path)) {
            throw 'Output did not retain its expected file identity.'
        }
        $b = Slurp $h 33554432
        if ($b.Length -lt 20 -or [BitConverter]::ToUInt16($b, 0) -ne 0x8664 -or
            [BitConverter]::ToUInt16($b, 16) -ne 0) { throw 'Not a standard AMD64 COFF object.' }
        $count = [BitConverter]::ToUInt16($b, 2)
        $sym = [long][BitConverter]::ToUInt32($b, 8)
        $n = [long][BitConverter]::ToUInt32($b, 12)
        $end = $sym + 18L * $n
        if (!$count -or !$n -or $sym -lt 20 + 40 * $count -or $end + 4 -gt $b.Length -or
            $n -gt 100000) { throw 'Unsupported or incomplete COFF tables.' }
        $strEnd = $end + [BitConverter]::ToUInt32($b, [int]$end)
        if ($strEnd -lt $end + 4 -or $strEnd -gt $b.Length) { throw 'Invalid COFF strings.' }
        $metadata = [Collections.Generic.List[string]]::new()
        $code = [Collections.Generic.HashSet[int]]::new()
        for ($j = 1; $j -le $count; $j++) {
            $at = 20 + 40 * ($j - 1)
            $short = [Text.Encoding]::ASCII.GetString($b, $at, 8).TrimEnd([char]0)
            # Record only these known names, never arbitrary string-table text.
            if ($short -cin @('.debug$S', '.chks64', '.drectve')) { $metadata.Add($short) }
            if ([BitConverter]::ToUInt32($b, $at + 36) -band 0x20) { [void]$code.Add($j) }
        }
        $required = if ($isEntry) {
            @($marker, 'mainCRTStartup', 'wang_hex_encode',
              'wang_fs_root_run_v1', 'wang_fs_root_after_v1', 'wang_fs_root_observe_v1',
              'wang_fs_root_body_fault_v1', 'wang_fs_root_cancel_v1',
              'wang_fs_root_worker_fault_v1', 'wang_fs_root_worker_stop_v1')
        } else { @('__chkstk', '_chkstk') }
        $found = [Collections.Generic.HashSet[string]]::new([StringComparer]::Ordinal)
        $undef = [Collections.Generic.HashSet[string]]::new([StringComparer]::Ordinal)
        for ($j = 0L; $j -lt $n;) {
            $at = [int]($sym + 18L * $j)
            $aux = $b[$at + 17]
            $j += 1L + $aux
            if ($j -gt $n) { throw 'Invalid COFF auxiliary records.' }
            if ([BitConverter]::ToUInt32($b, $at) -eq 0) {
                $off = $end + [BitConverter]::ToUInt32($b, $at + 4)
                if ($off -lt $end + 4 -or $off -ge $strEnd) { throw 'Invalid COFF symbol string.' }
                $stop = [Array]::IndexOf($b, [byte]0, [int]$off, [int]($strEnd - $off))
                if ($stop -lt 0) { throw 'Unterminated COFF symbol string.' }
                $name = [Text.Encoding]::ASCII.GetString($b, [int]$off, [int]($stop - $off))
            } else {
                $name = [Text.Encoding]::ASCII.GetString($b, $at, 8).TrimEnd([char]0)
            }
            $sec = [BitConverter]::ToInt16($b, $at + 12)
            $class = $b[$at + 16]
            if (($name.StartsWith($prefix, [StringComparison]::Ordinal) -and
                 (!$isEntry -or $name -cne $marker)) -or
                $name -cmatch '^(fsrl|fsrw|wang_fs_root_trial_|wang_fs_root_retire_witness_)') {
                throw 'Wrong checked ENTRY marker or an observation symbol.'
            }
            if ($name -cin $required -and ($class -ne 2 -or !$code.Contains($sec) -or !$found.Add($name))) {
                throw 'Expected a unique public code definition.'
            }
            if ($class -eq 2 -and $sec -eq 0) { [void]$undef.Add($name) }
        }
        if ($found.Count -ne $required.Count -or ($isEntry -and
              (!$undef.Contains('main') -or !$undef.Contains('wang_fs_root_image_v1'))) -or
            (!$isEntry -and $undef.Count)) {
            throw 'Missing expected code roles or unexpected stack dependencies.'
        }
        $holds.Add($h)
        $h = $null
        [ordered]@{
            sha256 = Hex $b; bytes = $b.Length; sections = $count; machine = 'AMD64-COFF'
            knownMetadata = @($metadata.ToArray()); roles = $required
        }
    } finally {
        if ($h) { $h.Dispose() }
    }
}
# Use Win32's job-list startup attribute: no tool instruction may execute
# outside its new Job, even when the parent is already in a nested Job.
Add-Type -TypeDefinition @'
using System;
using System.ComponentModel;
using System.Diagnostics;
using System.IO;
using System.Runtime.InteropServices;
using System.Text;
using System.Threading;
using Microsoft.Win32.SafeHandles;

public sealed class EntryProducerWin
{
    [StructLayout(LayoutKind.Sequential)] struct FileInfoNative {
        public uint Attr, CreationLo, CreationHi, AccessLo, AccessHi, WriteLo, WriteHi, Volume, SizeHi, SizeLo, Links, IndexHi, IndexLo;
    }
    [StructLayout(LayoutKind.Sequential)] struct Sec {
        public int Length; public IntPtr Descriptor;
        [MarshalAs(UnmanagedType.Bool)] public bool Inherit;
    }
    [StructLayout(LayoutKind.Sequential)] struct Start {
        public int Size; public IntPtr Reserved, Desktop, Title;
        public int X, Y, XSize, YSize, XCount, YCount, Fill, Flags;
        public short Show, ReservedCount; public IntPtr Reserved2, In, Out, Err;
    }
    [StructLayout(LayoutKind.Sequential)] struct StartEx {
        public Start Basic; public IntPtr Attributes;
    }
    [StructLayout(LayoutKind.Sequential)] struct Proc {
        public IntPtr Process, Thread; public uint Pid, Tid;
    }
    [StructLayout(LayoutKind.Sequential)] struct BasicLimits {
        public long PerProcessTime, PerJobTime; public uint Flags;
        public UIntPtr MinWorking, MaxWorking; public uint Limit;
        public UIntPtr Affinity; public uint Priority, Scheduling;
    }
    [StructLayout(LayoutKind.Sequential)] struct Counters {
        public ulong ReadOps, WriteOps, OtherOps, ReadBytes, WriteBytes, OtherBytes;
    }
    [StructLayout(LayoutKind.Sequential)] struct Limits {
        public BasicLimits Basic; public Counters Io;
        public UIntPtr ProcessMemory, JobMemory, PeakProcess, PeakJob;
    }
    [StructLayout(LayoutKind.Sequential)] struct Accounting {
        public long User, Kernel, PeriodUser, PeriodKernel;
        public uint PageFaults, Total, Active, Terminated;
    }
    [DllImport("kernel32.dll", SetLastError = true)] static extern bool GetFileInformationByHandle(SafeFileHandle h, out FileInfoNative info);
    [DllImport("kernel32.dll", CharSet = CharSet.Unicode, SetLastError = true)] static extern uint GetFinalPathNameByHandleW(SafeFileHandle f, StringBuilder p, uint length, uint flags);
    [DllImport("kernel32.dll", CharSet = CharSet.Unicode, SetLastError = true)] static extern bool CreateDirectoryW(string p, IntPtr sec);
    [DllImport("kernel32.dll", CharSet = CharSet.Unicode, SetLastError = true)] static extern SafeFileHandle CreateFileW(string p, uint access, uint share, ref Sec sec, uint mode, uint attr, IntPtr template);
    [DllImport("kernel32.dll", SetLastError = true)] static extern bool InitializeProcThreadAttributeList(IntPtr attrs, int count, int flags, ref IntPtr size);
    [DllImport("kernel32.dll", SetLastError = true)] static extern bool UpdateProcThreadAttribute(IntPtr attrs, uint flags, UIntPtr type, IntPtr value, UIntPtr size, IntPtr old, IntPtr retSize);
    [DllImport("kernel32.dll")] static extern void DeleteProcThreadAttributeList(IntPtr p);
    [DllImport("kernel32.dll", CharSet = CharSet.Unicode, SetLastError = true)] static extern bool CreateProcessW(string app, StringBuilder cmd, IntPtr procSec, IntPtr threadSec, bool inherit,
        uint flags, IntPtr env, string cwd, ref StartEx startup, out Proc process);
    [DllImport("kernel32.dll", CharSet = CharSet.Unicode, SetLastError = true)] static extern IntPtr CreateJobObjectW(IntPtr sec, string name);
    [DllImport("kernel32.dll", SetLastError = true)] static extern bool SetInformationJobObject(IntPtr job, int kind, ref Limits limits, uint size);
    [DllImport("kernel32.dll", SetLastError = true)] static extern bool QueryInformationJobObject(IntPtr job, int kind, out Accounting info, uint size, IntPtr used);
    [DllImport("kernel32.dll", EntryPoint = "QueryInformationJobObject", SetLastError = true)] static extern bool QueryJobIds(IntPtr job, int kind, IntPtr info, uint size, IntPtr used);
    [DllImport("kernel32.dll", SetLastError = true)] static extern bool IsProcessInJob(IntPtr process, IntPtr job, out bool belongs);
    [DllImport("kernel32.dll", SetLastError = true)] static extern bool TerminateJobObject(IntPtr job, uint code);
    [DllImport("kernel32.dll", SetLastError = true)] static extern bool TerminateProcess(IntPtr process, uint code);
    [DllImport("kernel32.dll", SetLastError = true)] static extern IntPtr OpenProcess(uint access, bool inherit, uint pid);
    [DllImport("kernel32.dll", CharSet = CharSet.Unicode, SetLastError = true)] static extern bool QueryFullProcessImageNameW(IntPtr process, uint flags, StringBuilder path, ref uint size);
    [DllImport("kernel32.dll", SetLastError = true)] static extern uint ResumeThread(IntPtr thread);
    [DllImport("kernel32.dll", SetLastError = true)] static extern uint WaitForSingleObject(IntPtr h, uint millis);
    [DllImport("kernel32.dll", SetLastError = true)] static extern bool GetExitCodeProcess(IntPtr process, out uint code);
    [DllImport("kernel32.dll")] static extern bool CloseHandle(IntPtr h);

    public sealed class Result {
        public bool BeforeExecution, Reaped, Natural, OwnedAuxStopped;
        public uint Exit;
    }
    static void Check(bool ok) { if (!ok) throw new Win32Exception(Marshal.GetLastWin32Error()); }
    static void Close(IntPtr p) { if (p != IntPtr.Zero) CloseHandle(p); }
    public static void NewDir(string path) { Check(CreateDirectoryW(path, IntPtr.Zero)); }
    public static string FileIdentity(SafeFileHandle file) {
        var text = new StringBuilder(32768);
        uint n = GetFinalPathNameByHandleW(file, text, (uint)text.Capacity, 0);
        Check(n != 0 && n < text.Capacity);
        FileInfoNative data;
        Check(GetFileInformationByHandle(file, out data));
        if (data.Links != 1 || (data.Attr & 0x410u) != 0) throw new IOException("Expected a single-link regular file.");
        return text.ToString();
    }
    static uint Active(IntPtr job) {
        Accounting data;
        Check(QueryInformationJobObject(job, 1, out data, (uint)Marshal.SizeOf<Accounting>(), IntPtr.Zero));
        return data.Active;
    }
    static bool IsOnly(IntPtr job, uint pid) {
        int cap = 8 + 2 * IntPtr.Size;
        IntPtr info = Marshal.AllocHGlobal(cap);
        try {
            return QueryJobIds(job, 3, info, (uint)cap, IntPtr.Zero) &&
                Marshal.ReadInt32(info, 0) == 1 && Marshal.ReadInt32(info, 4) == 1 &&
                (pid == 0 || Marshal.ReadIntPtr(info, 8).ToInt64() == pid);
        } finally { Marshal.FreeHGlobal(info); }
    }
    static string Image(IntPtr handle) {
        var text = new StringBuilder(32768); uint size = (uint)text.Capacity;
        Check(QueryFullProcessImageNameW(handle, 0, text, ref size));
        return text.ToString();
    }
    static bool IsMember(IntPtr p, IntPtr job) {
        bool belongs;
        return IsProcessInJob(p, job, out belongs) && belongs;
    }
    static bool StopReviewedAux(IntPtr job, string reviewedAux) {
        if (String.IsNullOrEmpty(reviewedAux) || Active(job) != 1 || !IsOnly(job, 0)) return false;
        IntPtr info = Marshal.AllocHGlobal(8 + IntPtr.Size);
        IntPtr p = IntPtr.Zero;
        try {
            if (!QueryJobIds(job, 3, info, (uint)(8 + IntPtr.Size), IntPtr.Zero) ||
                Marshal.ReadInt32(info, 0) != 1 || Marshal.ReadInt32(info, 4) != 1) return false;
            uint pid = checked((uint)Marshal.ReadIntPtr(info, 8).ToInt64());
            p = OpenProcess(0x101001, false, pid); // SYNCHRONIZE, QUERY_LIMITED_INFORMATION, TERMINATE
            if (p == IntPtr.Zero || !IsMember(p, job) || !IsOnly(job, pid) ||
                !String.Equals(Image(p), reviewedAux, StringComparison.OrdinalIgnoreCase)) return false;
            return TerminateProcess(p, 0xC000013A) && WaitForSingleObject(p, 3000) == 0;
        } finally { Close(p); Marshal.FreeHGlobal(info); }
    }
    static StringBuilder Command(string exe, string[] args) {
        // All args are fixed safe ASCII tokens, never shell or review text.
        if (exe.IndexOf('"') >= 0) throw new ArgumentException("Unexpected tool path.");
        var line = new StringBuilder("\"" + exe + "\"");
        foreach (string a in args) {
            foreach (char c in a)
                if (!(Char.IsAsciiLetterOrDigit(c) || "_-./\\=:".IndexOf(c) >= 0))
                    throw new ArgumentException("Unexpected tool argument.");
            if (a.EndsWith("\\", StringComparison.Ordinal)) throw new ArgumentException("Unexpected tool argument.");
            line.Append(' ').Append(a);
        }
        return line;
    }
    public static Result Run(string exe, string[] args, string cwd, string environment, uint milliseconds,
        string logBase, string reviewedAux)
    {
        IntPtr job = IntPtr.Zero, attrs = IntPtr.Zero, jobList = IntPtr.Zero, handles = IntPtr.Zero, env = IntPtr.Zero;
        bool initialized = false, resumed = false, reaped = false;
        Proc p = new Proc();
        try {
            job = CreateJobObjectW(IntPtr.Zero, null); Check(job != IntPtr.Zero);
            var limits = new Limits(); limits.Basic.Flags = 0x2000; // KILL_ON_JOB_CLOSE
            Check(SetInformationJobObject(job, 9, ref limits, (uint)Marshal.SizeOf<Limits>()));
            var sec = new Sec { Length = Marshal.SizeOf<Sec>(), Inherit = true };
            using (var input = CreateFileW("NUL", 0x80000000, 3, ref sec, 3, 0x80, IntPtr.Zero))
            using (var output = CreateFileW(logBase + ".out", 0x40000000, 1, ref sec, 1, 0x80, IntPtr.Zero))
            using (var error = CreateFileW(logBase + ".err", 0x40000000, 1, ref sec, 1, 0x80, IntPtr.Zero)) {
                Check(!input.IsInvalid && !output.IsInvalid && !error.IsInvalid);
                IntPtr capacity = IntPtr.Zero;
                InitializeProcThreadAttributeList(IntPtr.Zero, 2, 0, ref capacity);
                Check(capacity != IntPtr.Zero);
                attrs = Marshal.AllocHGlobal(capacity);
                Check(InitializeProcThreadAttributeList(attrs, 2, 0, ref capacity));
                initialized = true;
                jobList = Marshal.AllocHGlobal(IntPtr.Size);
                Marshal.WriteIntPtr(jobList, job);
                Check(UpdateProcThreadAttribute(attrs, 0, (UIntPtr)0x2000d, jobList, (UIntPtr)(uint)IntPtr.Size, IntPtr.Zero, IntPtr.Zero));
                handles = Marshal.AllocHGlobal(3 * IntPtr.Size);
                Marshal.WriteIntPtr(handles, 0, input.DangerousGetHandle());
                Marshal.WriteIntPtr(handles, IntPtr.Size, output.DangerousGetHandle());
                Marshal.WriteIntPtr(handles, 2 * IntPtr.Size, error.DangerousGetHandle());
                Check(UpdateProcThreadAttribute(attrs, 0, (UIntPtr)0x20002, handles, (UIntPtr)(uint)(3 * IntPtr.Size), IntPtr.Zero, IntPtr.Zero));
                var startup = new StartEx { Attributes = attrs };
                startup.Basic.Size = Marshal.SizeOf<StartEx>();
                startup.Basic.Flags = 0x100;
                startup.Basic.In = input.DangerousGetHandle();
                startup.Basic.Out = output.DangerousGetHandle();
                startup.Basic.Err = error.DangerousGetHandle();
                env = Marshal.StringToHGlobalUni(environment);
                var clock = Stopwatch.StartNew();
                Check(CreateProcessW(exe, Command(exe, args), IntPtr.Zero, IntPtr.Zero, true,
                    0x08080404u, env, cwd, ref startup, out p)); // no window, extended, Unicode, suspended
                if (!IsMember(p.Process, job) || !IsOnly(job, p.Pid) ||
                    !String.Equals(Image(p.Process), exe, StringComparison.OrdinalIgnoreCase))
                    throw new IOException("Unexpected initial Job or process identity.");
                if (ResumeThread(p.Thread) != 1) throw new IOException("Could not resume exactly the admitted tool.");
                resumed = true;
                var outcome = new Result { BeforeExecution = true };
                if (WaitForSingleObject(p.Process, (uint)Math.Max(0, (long)milliseconds - clock.ElapsedMilliseconds)) != 0)
                    throw new IOException("Tool did not complete within its budget.");
                Check(GetExitCodeProcess(p.Process, out outcome.Exit));
                if (outcome.Exit != 0) throw new IOException("Tool exited unsuccessfully: " + outcome.Exit);
                long soft = Math.Min(milliseconds, clock.ElapsedMilliseconds + 2000);
                while (Active(job) > 0 && clock.ElapsedMilliseconds < soft) Thread.Sleep(10);
                outcome.Natural = Active(job) == 0;
                if (!outcome.Natural && clock.ElapsedMilliseconds + 3000 < milliseconds) {
                    // Output is captured into two direct private files. This is
                    // authorized only after root exit and a sole owned verified
                    // auxiliary. Closed output files are read after Active=0.
                    outcome.OwnedAuxStopped = StopReviewedAux(job, reviewedAux);
                }
                while (Active(job) > 0 && clock.ElapsedMilliseconds < milliseconds && outcome.OwnedAuxStopped)
                    Thread.Sleep(10);
                outcome.Reaped = Active(job) == 0;
                if (!outcome.Reaped || (!outcome.Natural && !outcome.OwnedAuxStopped))
                    throw new IOException("The owned Job did not stop cleanly.");
                reaped = true;
                return outcome;
            }
        } finally {
            if (!resumed && p.Process != IntPtr.Zero && !IsMember(p.Process, job) && WaitForSingleObject(p.Process, 0) == 258) {
                // Returned handle of this exact suspended process only.
                TerminateProcess(p.Process, 0xC000013A);
                WaitForSingleObject(p.Process, 2000);
            }
            // On a failed path, request bounded cleanup only for this Job.
            // Do not replace the first failure or claim natural reaping.
            if (!reaped && job != IntPtr.Zero) {
                try {
                    if (Active(job) != 0 && TerminateJobObject(job, 0xC000013A)) {
                        var cleanup = Stopwatch.StartNew();
                        while (Active(job) != 0 && cleanup.ElapsedMilliseconds < 3000) Thread.Sleep(10);
                    }
                } catch (Win32Exception) {}
            }
            // Kill-on-close is the final backstop, not success evidence.
            Close(job); Close(p.Thread); Close(p.Process);
            if (env != IntPtr.Zero) Marshal.FreeHGlobal(env);
            if (initialized) DeleteProcThreadAttributeList(attrs);
            if (handles != IntPtr.Zero) Marshal.FreeHGlobal(handles);
            if (jobList != IntPtr.Zero) Marshal.FreeHGlobal(jobList);
            if (attrs != IntPtr.Zero) Marshal.FreeHGlobal(attrs);
        }
    }
}
'@

# All output is newly created outside the source checkout.
if ([IO.Path]::GetFullPath($OutputDirectory) -cne $OutputDirectory -or
    [string]::Equals($repo, $OutputDirectory, [StringComparison]::OrdinalIgnoreCase) -or
    $OutputDirectory.StartsWith($repo.TrimEnd('\') + '\', [StringComparison]::OrdinalIgnoreCase) -or
    (Test-Path -LiteralPath $OutputDirectory)) {
    throw 'Use a fresh, canonical output directory outside the checkout.'
}
$outputParent = [IO.Path]::GetDirectoryName($OutputDirectory)
Literal $outputParent
if ((Get-Item -LiteralPath $outputParent) -isnot [IO.DirectoryInfo]) { throw 'Expected an output parent directory.' }
$created = $false
$phase = 'review'
$firstError = $null
try {
    $ticket = $ReviewSha256.ToLowerInvariant()
    $reviewStream = File-Lock $ReviewFile $ticket
    $review = $utf8.GetString((Slurp $reviewStream 1048576)) | ConvertFrom-Json -AsHashtable -Depth 8
    Fields $review @('format', 'reviewedCommit', 'reviewedTree', 'launcherSha256', 'sourceSha256', 'tools')
    if ($review.format -cne 'wang-checked-entry-local-review/1' -or
        $review.reviewedCommit -cnotmatch '^[a-f0-9]{40}$' -or $review.reviewedTree -cnotmatch '^[a-f0-9]{40}$') {
        throw 'Unsupported independently prepared input review.'
    }
    [void](File-Lock $scriptPath $review.launcherSha256)
    Fields $review.sourceSha256 $files
    if ($review.tools -is [Collections.IDictionary] -and $review.tools.Keys -ccontains 'vctip.exe') {
        $roleNames += @('vctip.exe')
    }
    Fields $review.tools $roleNames
    $toolDir = $null
    $toolIdentity = [ordered]@{}
    foreach ($role in $roleNames) {
        $tool = $review.tools[$role]
        Fields $tool @('path', 'sha256', 'version')
        if ([IO.Path]::GetFileName($tool.path) -cne $role -or !$tool.version -or
            $tool.version -notmatch '^[0-9][0-9A-Za-z .,_()-]{0,79}$') { throw 'Unsupported reviewed tool role.' }
        $parent = [IO.Path]::GetDirectoryName($tool.path)
        if (!$toolDir) { $toolDir = $parent }
        if ($parent -cne $toolDir -or !$toolDir.EndsWith('\Hostx64\x64', [StringComparison]::OrdinalIgnoreCase)) {
            throw 'All reviewed tools must come from the same x64 host/target tool directory.'
        }
        [void](File-Lock $tool.path $tool.sha256)
        if ([Diagnostics.FileVersionInfo]::GetVersionInfo($tool.path).FileVersion -cne $tool.version) {
            throw 'Reviewed tool file version differs.'
        }
        $toolIdentity[$role] = [ordered]@{sha256 = $tool.sha256; version = $tool.version}
    }

    $snapshots = [ordered]@{}
    $digest = [Security.Cryptography.IncrementalHash]::CreateHash([Security.Cryptography.HashAlgorithmName]::SHA256)
    try {
        Hash-Field $digest ($utf8.GetBytes($prefix))
        Hash-Field $digest ($utf8.GetBytes(($clFlags -join ' ') + ' ' + $markerFlag))
        foreach ($name in $files) {
            $physical = Join-Path $source $name.Replace('/', '\')
            $stream = File-Lock $physical $review.sourceSha256[$name]
            $bytes = Slurp $stream 4194304
            $snapshots[$name] = $bytes
            if ($name -cne 'chkstk.asm') {
                Hash-Field $digest ($utf8.GetBytes($name))
                Hash-Field $digest $bytes
            }
        }
        $marker = $prefix + [Convert]::ToHexString($digest.GetHashAndReset()).ToLowerInvariant()
    } finally { $digest.Dispose() }

    $osDir = Windows-SystemDirectory
    if ($osDir.Length -lt 4 -or $toolDir.Contains(';')) { throw 'Unexpected tool environment.' }

    $phase = 'staging'
    [EntryProducerWin]::NewDir($OutputDirectory)
    $created = $true
    Literal $OutputDirectory
    $srcDir = Join-Path $OutputDirectory 'src'
    $tmpDir = Join-Path $OutputDirectory 'tmp'
    [EntryProducerWin]::NewDir($srcDir)
    [EntryProducerWin]::NewDir((Join-Path $srcDir 'fs_root'))
    [EntryProducerWin]::NewDir($tmpDir)
    foreach ($name in $files) {
        $staged = Join-Path $srcDir $name.Replace('/', '\')
        Put $staged $snapshots[$name]
        [void](File-Lock $staged $review.sourceSha256[$name])
    }
    $envBlock = (@(
        ('PATH=' + $toolDir + ';' + (Join-Path $osDir 'System32')),
        ('SystemDrive=' + $osDir.Substring(0, 2)), ('SystemRoot=' + $osDir),
        ('TEMP=' + $tmpDir), ('TMP=' + $tmpDir), ('WINDIR=' + $osDir)
    ) -join [char]0) + [char]0 # StringToHGlobalUni appends the final NUL.
    $reviewedAux = if ($review.tools.Keys -ccontains 'vctip.exe') { $review.tools['vctip.exe'].path } else { $null }

    $phase = 'entry'
    $entryArgs = @($clFlags) + @(($markerFlag + $marker), '/Foentry.obj', 'src\runtime.c')
    $entryRun = [EntryProducerWin]::Run($review.tools['cl.exe'].path, $entryArgs, $OutputDirectory,
        $envBlock, 120000, (Join-Path $OutputDirectory 'entry-tool'), $reviewedAux)
    $entry = Role-Object (Join-Path $OutputDirectory 'entry.obj') $marker $true
    $phase = 'stack'
    $stackRun = [EntryProducerWin]::Run($review.tools['ml64.exe'].path,
        @('/nologo', '/c', '/Fostack.obj', 'src\chkstk.asm'), $OutputDirectory,
        $envBlock, 30000, (Join-Path $OutputDirectory 'stack-tool'), $null)
    $stack = Role-Object (Join-Path $OutputDirectory 'stack.obj') $marker $false
    if ($entry.sha256 -ceq $stack.sha256) { throw 'Nonexclusive measured object roles.' }

    $phase = 'receipt'
    $result = [ordered]@{
        format = 'wang-checked-entry-local-result/1'; inputReviewSha256 = $ticket
        reviewedCommit = $review.reviewedCommit; reviewedTree = $review.reviewedTree
        gitIdentityMeasured = $false
        sourceSha256 = $review.sourceSha256; tools = $toolIdentity; marker = $marker
        entryFlags = $entryArgs; stackFlags = @('/nologo', '/c', '/Fostack.obj', 'src\chkstk.asm')
        entry = $entry; stack = $stack
        compilerJob = $entryRun; assemblerJob = $stackRun
        authoritativeReadObservation = $false; fullLinkClosureVerified = $false
        outputReproducibilityVerified = $false; provisioned = $false; approved = $false; releaseEligible = $false
    }
    Put (Join-Path $OutputDirectory 'unapproved-result.json') ($utf8.GetBytes(($result | ConvertTo-Json -Depth 12) + [char]10))
} catch {
    # Save the original ErrorRecord before classifying, reporting or cleaning up.
    $firstError = $_
} finally {
    foreach ($hold in $holds) {
        try {
            $hold.Dispose()
        } catch {
            if ($null -eq $firstError) {
                $firstError = $_
                $phase = 'cleanup'
            }
        }
    }
}
if ($null -ne $firstError) {
    $reason = 'producer_error'
    $nativeCode = $null
    try {
        $cause = $firstError.Exception.GetBaseException()
        if ($cause -is [ComponentModel.Win32Exception]) {
            $reason = 'win32_error'
            $nativeCode = $cause.NativeErrorCode
        } elseif ($cause -is [UnauthorizedAccessException]) {
            $reason = 'access_error'
        } elseif ($cause -is [IO.IOException]) {
            $reason = 'io_error'
        }
    } catch {
        # Classification is optional; do not replace the first error.
        $reason = 'producer_error'
        $nativeCode = $null
    }
    if ($created) {
        try {
            # This local machine-readable notice never contains exception text,
            # paths, payloads, process IDs or diagnostic stack traces.
            $failure = [ordered]@{format = 'wang-checked-entry-local-failure/1'; phase = $phase
                reason = $reason; nativeCode = $nativeCode; approved = $false; releaseEligible = $false}
            Put (Join-Path $OutputDirectory 'failed.json') ($utf8.GetBytes(($failure | ConvertTo-Json -Compress) + [char]10))
        } catch {
            # Refuse to let an unavailable or conflicting receipt hide the error.
        }
    }
    # Raw private stderr is for the local operator, not for publication.
    $PSCmdlet.ThrowTerminatingError($firstError)
}
Write-Output 'Produced two unapproved local COFF inputs. No pairing or release approval was written.'
