// Source-only extension of the digest-pinned Win64 Cap1 evidence helper.
// Append to its C# source after the exact reviewed partial-class adaptation.
// No general executable, argv, environment, input stream or Job handle API.

public sealed partial class WangResumableJob {
    const int ProtectedCOutputCap = 8192;
    const int ProtectedCInputCap = 9 * 1024 - 1;
    const int ProtectedWallMs = 20000;
    const int ProtectedCleanupMs = 5000;

    [StructLayout(LayoutKind.Sequential)]
    struct ProtectedFileInfo {
        public uint Attributes, CreationLow, CreationHigh, AccessLow, AccessHigh, WriteLow, WriteHigh;
        public uint Volume, SizeHigh, SizeLow, Links, IdHigh, IdLow;
    }

    [StructLayout(LayoutKind.Sequential)]
    struct ProtectedDisposition { public byte DeleteFile; }

    [StructLayout(LayoutKind.Sequential)]
    struct ProtectedStartup {
        public uint Size;
        public IntPtr Reserved, Desktop, Title;
        public uint X, Y, Width, Height, XChars, YChars, Fill, Flags;
        public ushort Show, ReservedSize;
        public IntPtr ReservedData, Input, Output, Error;
    }

    [StructLayout(LayoutKind.Sequential)]
    struct ProtectedExtendedStartup {
        public ProtectedStartup Startup;
        public IntPtr Attributes;
    }

    [StructLayout(LayoutKind.Sequential)]
    struct ProtectedProcessInfo {
        public IntPtr Process, Thread;
        public uint Pid, Tid;
    }

    [DllImport("kernel32.dll", EntryPoint="QueryInformationJobObject", ExactSpelling=true, SetLastError=true)]
    static extern bool QueryProtectedLimits(SafeFileHandle job, int cls, out ExtendedLimits limits, int size, IntPtr resultSize);
    [DllImport("kernel32.dll", CharSet=CharSet.Unicode, ExactSpelling=true, SetLastError=true)]
    static extern SafeFileHandle CreateFileW(string path, uint access, uint share, IntPtr security, uint creation, uint flags, IntPtr template);
    [DllImport("kernel32.dll", ExactSpelling=true, SetLastError=true)]
    static extern bool GetFileInformationByHandle(SafeFileHandle handle, out ProtectedFileInfo file);
    [DllImport("kernel32.dll", CharSet=CharSet.Unicode, ExactSpelling=true, SetLastError=true)]
    static extern uint GetFinalPathNameByHandleW(SafeFileHandle handle, StringBuilder path, uint size, uint flags);
    [DllImport("kernel32.dll", ExactSpelling=true, SetLastError=true)]
    static extern bool SetFilePointerEx(SafeFileHandle handle, long distance, out long offset, uint origin);
    [DllImport("kernel32.dll", ExactSpelling=true, SetLastError=true)]
    static extern bool SetFileInformationByHandle(SafeFileHandle handle, int informationClass,
        ref ProtectedDisposition disposition, uint size);
    [DllImport("kernel32.dll", ExactSpelling=true, SetLastError=true)]
    static extern bool CreatePipe(out SafeFileHandle read, out SafeFileHandle write, IntPtr security, uint size);
    [DllImport("kernel32.dll", ExactSpelling=true, SetLastError=true)]
    static extern bool SetHandleInformation(SafeFileHandle handle, uint mask, uint flags);
    [DllImport("kernel32.dll", ExactSpelling=true, SetLastError=true)]
    static extern bool InitializeProcThreadAttributeList(IntPtr list, int count, uint flags, ref UIntPtr size);
    [DllImport("kernel32.dll", ExactSpelling=true, SetLastError=true)]
    static extern bool UpdateProcThreadAttribute(IntPtr list, uint flags, UIntPtr key, IntPtr value, UIntPtr size, IntPtr previous, IntPtr returned);
    [DllImport("kernel32.dll", ExactSpelling=true)]
    static extern void DeleteProcThreadAttributeList(IntPtr list);
    [DllImport("kernel32.dll", CharSet=CharSet.Unicode, ExactSpelling=true, SetLastError=true)]
    static extern bool CreateProcessW(string image, StringBuilder command, IntPtr procSecurity, IntPtr threadSecurity,
        [MarshalAs(UnmanagedType.Bool)] bool inherit, uint flags, IntPtr env, string cwd,
        ref ProtectedExtendedStartup startup, out ProtectedProcessInfo process);
    [DllImport("kernel32.dll", ExactSpelling=true, SetLastError=true)]
    static extern uint GetProcessId(SafeProcessHandle process);
    [DllImport("kernel32.dll", ExactSpelling=true, SetLastError=true)]
    static extern bool GetProcessTimes(SafeProcessHandle process, out long created, out long exited, out long kernel, out long user);
    [DllImport("kernel32.dll", ExactSpelling=true, SetLastError=true)]
    static extern uint ResumeThread(SafeFileHandle thread);
    [DllImport("kernel32.dll", ExactSpelling=true, SetLastError=true)]
    static extern uint WaitForSingleObject(SafeProcessHandle process, uint milliseconds);
    [DllImport("kernel32.dll", ExactSpelling=true, SetLastError=true)]
    static extern bool GetExitCodeProcess(SafeProcessHandle process, out uint exit);

    // All messages are fixed and contain no fixture material, provider
    // inputs, captured failure text, or credentials.
    static void ProtectedNeed(bool ok, string what) {
        if (!ok) throw new IOException("Protected C fixture: " + what);
    }

    static string ProtectedLocal(string path) {
        ProtectedNeed(path != null && path.Length > 3 && path.Length < 1024
            && path[1] == ':' && path[2] == '\\'
            && String.Equals(Path.GetFullPath(path), path, StringComparison.Ordinal)
            && !path.Contains('"') && !path.Contains('\0') && path.IndexOf(':', 2) < 0,
            "noncanonical local role path");
        return path;
    }

    static ProtectedFileInfo ProtectedInfo(SafeFileHandle handle, string path, bool directory) {
        var final = new StringBuilder(1024);
        uint n = GetFinalPathNameByHandleW(handle, final, (uint)final.Capacity, 0);
        ProtectedNeed(n != 0 && n < final.Capacity
            && String.Equals(final.ToString(), @"\\?\" + path, StringComparison.Ordinal),
            "noncanonical role handle");
        ProtectedNeed(GetFileInformationByHandle(handle, out var stat)
            && (stat.Attributes & 0x440u) == 0
            && ((stat.Attributes & 0x10u) != 0) == directory
            && (stat.IdHigh | stat.IdLow) != 0, "redirected or invalid role handle");
        return stat;
    }

    static SafeFileHandle ProtectedDir(string path) {
        path = ProtectedLocal(path);
        var h = CreateFileW(@"\\?\" + path, 0x80, 1, IntPtr.Zero, 3, 0x02200000, IntPtr.Zero);
        try {
            ProtectedNeed(!h.IsInvalid, "could not hold ordinary role directory");
            _ = ProtectedInfo(h, path, true);
            return h;
        } catch { h.Dispose(); throw; }
    }

    static SafeFileHandle ProtectedOpenLeaf(string path) {
        var h = CreateFileW(@"\\?\" + ProtectedLocal(path), 0x80000000, 1,
            IntPtr.Zero, 3, 0x00200000, IntPtr.Zero);
        if (!h.IsInvalid) return h;
        h.Dispose();
        throw new IOException("Protected C fixture: could not hold a leaf input");
    }

    static string ProtectedSha(byte[] data) => Convert.ToHexString(
        System.Security.Cryptography.SHA256.HashData(data));

    sealed class ProtectedPinned : IDisposable {
        readonly FileStream held;
        readonly ProtectedFileInfo info;
        public readonly string Path, Digest, Identity;
        public readonly int Bytes;
        public ProtectedPinned(string path, string digest, int cap, bool input, bool resume, int expectedLength) {
            Path = ProtectedLocal(path);
            ProtectedNeed(digest != null && digest.Length == 64, "invalid role digest");
            var h = ProtectedOpenLeaf(Path);
            try {
                info = ProtectedInfo(h, Path, false);
                ProtectedNeed(info.Links == 1 && (info.Attributes & 0x200u) == 0 && info.SizeHigh == 0
                    && info.SizeLow > 0 && info.SizeLow <= cap, "unbounded or nonordinary role");
                Bytes = checked((int)info.SizeLow);
                Identity = ProtectedIdentity(info);
                held = new FileStream(h, FileAccess.Read);
                try {
                    if (input) {
                        ProtectedNeed(Bytes == expectedLength, "wrong input size");
                        byte[] frame = new byte[Bytes];
                        try {
                            held.ReadExactly(frame);
                            ProtectedNeed(held.ReadByte() == -1, "trailing input bytes");
                            Digest = ProtectedSha(frame);
                            ProtectedFrame(frame, resume);
                        } finally { Array.Clear(frame); }
                    } else {
                        Digest = Convert.ToHexString(System.Security.Cryptography.SHA256.HashData(held));
                    }
                    ProtectedNeed(Digest == digest, "unapproved role digest");
                } catch { held.Dispose(); throw; }
            } catch { h.Dispose(); throw; }
        }
        public SafeFileHandle OpenFreshInput() {
            // A new CreateFile, not DuplicateHandle/FileStream.SafeFileHandle
            // of the hash descriptor. Inherited I/O starts at native offset zero.
            var h = ProtectedOpenLeaf(Path);
            try {
                var fresh = ProtectedInfo(h, Path, false);
                ProtectedNeed(fresh.Volume == info.Volume && fresh.IdHigh == info.IdHigh && fresh.IdLow == info.IdLow
                    && fresh.Links == 1 && fresh.SizeHigh == 0 && fresh.SizeLow == info.SizeLow
                    && SetFilePointerEx(h, 0, out long offset, 1) && offset == 0, "input identity or cursor changed");
                return h;
            } catch { h.Dispose(); throw; }
        }
        public void Dispose() { held.Dispose(); }
    }

    static string ProtectedIdentity(ProtectedFileInfo info) =>
        $"{info.Volume:X8}:{info.IdHigh:X8}{info.IdLow:X8}";

    static string ProtectedInputPath(string root, bool resume) =>
        Path.Combine(root, resume ? "resume.stdin.hex" : "transition.stdin.hex");

    public static string IdentifyCreatedProtectedCInput(string approvedCaseRoot, bool resume,
        FileStream writer, string sha256, int length)
    {
        string root = ProtectedLocal(approvedCaseRoot);
        using var heldRoot = ProtectedDir(root);
        string path = ProtectedInputPath(root, resume);
        ProtectedNeed(writer != null && writer.CanRead && writer.CanWrite && !writer.IsAsync
            && writer.Name == path && length > 0 && length <= ProtectedCInputCap
            && writer.Length == length, "unadmitted exact input writer");
        // Observe the original exclusive creator, before its handle can be
        // replaced at the pathname. The launch later consumes this FileId.
        var handle = writer.SafeFileHandle;
        var before = ProtectedInfo(handle, path, false);
        string identity = ProtectedIdentity(before);
        ProtectedNeed(ProtectedRetiredInputMatches(before, identity, length), "nonordinary input writer");
        byte[] frame = new byte[length];
        try {
            writer.Position = 0;
            writer.ReadExactly(frame);
            ProtectedNeed(writer.ReadByte() == -1 && ProtectedSha(frame) == sha256
                && ProtectedRetiredInputMatches(ProtectedInfo(handle, path, false), identity, length),
                "exact input writer changed");
            ProtectedFrame(frame, resume);
        } finally { Array.Clear(frame); }
        return identity;
    }

    // Retired only through the same confirmed DELETE handle. The file must
    // still be the already witnessed role, not just match a pathname/hash.
    public static string RetirePreparedProtectedCInput(string approvedCaseRoot, bool resume,
        string identity, string sha256, int length)
    {
        try {
            ProtectedNeed(length > 0 && length <= ProtectedCInputCap && identity != null
                && identity.Length == 25 && sha256 != null && sha256.Length == 64, "unadmitted input retirement");
            string root = ProtectedLocal(approvedCaseRoot);
            using var heldRoot = ProtectedDir(root);
            string path = ProtectedInputPath(root, resume);
            using (var deletion = CreateFileW(@"\\?\" + path, 0x80010000, 0,
                IntPtr.Zero, 3, 0x00200000, IntPtr.Zero))
            {
                if (deletion.IsInvalid)
                    return Marshal.GetLastWin32Error() == 2 ? "absent" : "retained";
                var before = ProtectedInfo(deletion, path, false);
                ProtectedNeed(ProtectedRetiredInputMatches(before, identity, length), "input identity not retained");
                using var stream = new FileStream(deletion, FileAccess.Read);
                ProtectedNeed(Convert.ToHexString(System.Security.Cryptography.SHA256.HashData(stream)) == sha256
                    && ProtectedRetiredInputMatches(ProtectedInfo(deletion, path, false), identity, length),
                    "input changed before retirement");
                var mark = new ProtectedDisposition { DeleteFile = 1 }; // FileDispositionInfo
                ProtectedNeed(SetFileInformationByHandle(deletion, 4, ref mark, 1), "exact input retirement refused");
            }
            using var check = CreateFileW(@"\\?\" + path, 0x80, 7,
                IntPtr.Zero, 3, 0x00200000, IntPtr.Zero);
            return check.IsInvalid && Marshal.GetLastWin32Error() == 2 ? "removed" : "retained";
        } catch {
            return "retained";
        }
    }

    static bool ProtectedRetiredInputMatches(ProtectedFileInfo stat, string identity, int length) =>
        stat.Links == 1 && (stat.Attributes & 0x200u) == 0 && stat.SizeHigh == 0 && stat.SizeLow == length
        && ProtectedIdentity(stat) == identity;

    static bool ProtectedHex(int ch) => (ch >= '0' && ch <= '9') || (ch >= 'a' && ch <= 'f');

    static void ProtectedFrame(byte[] frame, bool resume) {
        int lines = 0, width = 0;
        foreach (byte ch in frame) {
            if (ch == 10) {
                int len = lines < 7 ? 64 : lines < 9 ? -1 : lines == 9 && resume ? 224 : 0;
                ProtectedNeed(len > 0 ? width == len : len == -1 && width > 0 && width <= 4000 && (width & 1) == 0,
                    "invalid fixed input frame");
                lines++;
                width = 0;
            } else {
                ProtectedNeed(ProtectedHex(ch), "invalid character in fixed input frame");
                width++;
            }
        }
        ProtectedNeed(width == 0 && lines == (resume ? 10 : 9), "wrong fixed input line count");
    }

    static uint ProtectedLeft(Stopwatch watch) => (uint)Math.Clamp(ProtectedWallMs - watch.ElapsedMilliseconds, 0L, ProtectedWallMs);

    // Concurrent output drains only. Input is a native regular file and
    // has no writer, task, or managed redirect pipe.
    static byte[] ProtectedDrain(SafeFileHandle handle) {
        using var stream = new FileStream(handle, FileAccess.Read);
        using var tap = new WangEvidencePipe(stream);
        var chunk = new byte[512];
        int seen = 0;
        while (true) {
            int n = tap.Read(chunk, 0, Math.Min(chunk.Length, ProtectedCOutputCap + 1 - seen));
            if (n == 0) break;
            seen += n;
            ProtectedNeed(seen <= ProtectedCOutputCap, "stream byte cap");
        }
        return tap.Snapshot();
    }

    static void ProtectedSetAttribute(IntPtr list, uint attr, IntPtr values, IntPtr[] handles) {
        Marshal.Copy(handles, 0, values, handles.Length);
        ProtectedNeed(UpdateProcThreadAttribute(list, 0, new UIntPtr(attr), values,
            new UIntPtr((uint)(IntPtr.Size * handles.Length)), IntPtr.Zero, IntPtr.Zero), "could not set launch attribute");
    }

    static ProtectedProcessInfo ProtectedCreate(SafeFileHandle cap1, string image, string bin, string mode, string env,
        SafeFileHandle input, SafeFileHandle output, SafeFileHandle error)
    {
        UIntPtr size = UIntPtr.Zero;
        ProtectedNeed(!InitializeProcThreadAttributeList(IntPtr.Zero, 2, 0, ref size)
            && Marshal.GetLastWin32Error() == 122 && size.ToUInt64() > 0 && size.ToUInt64() < 65536,
            "unexpected attribute list size");
        IntPtr list = IntPtr.Zero, jobList = IntPtr.Zero, handles = IntPtr.Zero, block = IntPtr.Zero;
        bool started = false;
        try {
            list = Marshal.AllocHGlobal(checked((int)size.ToUInt64()));
            jobList = Marshal.AllocHGlobal(IntPtr.Size);
            handles = Marshal.AllocHGlobal(3 * IntPtr.Size);
            block = Marshal.StringToHGlobalUni(env);
            started = InitializeProcThreadAttributeList(list, 2, 0, ref size);
            ProtectedNeed(started, "could not initialize launch attributes");
            ProtectedNeed(SetHandleInformation(input, 1, 1) && SetHandleInformation(output, 1, 1)
                && SetHandleInformation(error, 1, 1), "could not mark exact standard handles");
            IntPtr[] stdio = { input.DangerousGetHandle(), output.DangerousGetHandle(), error.DangerousGetHandle() };
            ProtectedSetAttribute(list, 0x0002000D, jobList, new[] { cap1.DangerousGetHandle() }); // JOB_LIST
            ProtectedSetAttribute(list, 0x00020002, handles, stdio); // HANDLE_LIST
            var startup = new ProtectedExtendedStartup {
                Startup = new ProtectedStartup {
                    Size = (uint)Marshal.SizeOf<ProtectedExtendedStartup>(), Flags = 0x100,
                    Input = stdio[0], Output = stdio[1], Error = stdio[2],
                },
                Attributes = list,
            };
            var argv = new StringBuilder("\"" + image + "\" " + mode);
            // CREATE_SUSPENDED | DETACHED_PROCESS | CREATE_UNICODE_ENVIRONMENT
            // | EXTENDED_STARTUPINFO_PRESENT. No shell or breakaway.
            bool ok = CreateProcessW(image, argv, IntPtr.Zero, IntPtr.Zero, true, 0x0008040C, block, bin,
                ref startup, out var pi);
            GC.KeepAlive(cap1);
            GC.KeepAlive(input);
            GC.KeepAlive(output);
            GC.KeepAlive(error);
            ProtectedNeed(ok, "suspended creation refused");
            return pi;
        } finally {
            if (started) DeleteProcThreadAttributeList(list);
            if (block != IntPtr.Zero) Marshal.FreeHGlobal(block);
            if (handles != IntPtr.Zero) Marshal.FreeHGlobal(handles);
            if (jobList != IntPtr.Zero) Marshal.FreeHGlobal(jobList);
            if (list != IntPtr.Zero) Marshal.FreeHGlobal(list);
        }
    }

    public sealed class ProtectedCResult {
        public uint Pid, Exit, ActiveAtExit, ActiveFinal;
        public string Role, CreatedUtc, ImageSha256, StdoutSha256, StderrSha256;
        public string InputSha256, InputIdentity, ImageIdentity, DllIdentity;
        public int InputBytes;
        public byte[] TransitionRecord;
        public bool BeforeExecution, StdoutEof, StderrEof, Reaped, Natural;
    }

    static byte[] ProtectedResultRecord(byte[] stdout, bool resume) {
        string text = new UTF8Encoding(false, true).GetString(stdout);
        if (text.EndsWith("\r\n", StringComparison.Ordinal)) text = text.Substring(0, text.Length - 2);
        else if (text.EndsWith("\n", StringComparison.Ordinal)) text = text.Substring(0, text.Length - 1);
        else throw new IOException("Protected C fixture: missing output terminator");
        const string start = "WANG_PROTECTED_C_TRANSITION/1 A=42 B=47 record=";
        if (resume) {
            ProtectedNeed(text == "WANG_PROTECTED_C_REOPEN/1 sequence=42 cold=905", "wrong enrolled result");
            return Array.Empty<byte>();
        }
        ProtectedNeed(text.StartsWith(start, StringComparison.Ordinal) && text.Length == start.Length + 224,
            "wrong transition result");
        for (int i = start.Length; i < text.Length; ++i)
            ProtectedNeed(ProtectedHex(text[i]), "noncanonical result record");
        return Convert.FromHexString(text.Substring(start.Length));
    }

    // The receipt caller is the scoped, independently pinned build/input
    // coordinator. There are no application paths, argv or arbitrary stage
    // roles: only pre-created canonical bin/, temp/, and the two file names.
    public static ProtectedCResult RunPreparedProtectedCFixture(
        string approvedCaseRoot, string approvedWindowsDirectory, bool resume,
        string exeSha256, string dllSha256, string inputSha256, int inputBytes, string inputIdentity)
    {
        ProtectedNeed(IntPtr.Size == 8 && Marshal.SizeOf<ProtectedExtendedStartup>() == 112
            && Marshal.SizeOf<ProtectedProcessInfo>() == 24, "wrong Win64 native layout");
        string root = ProtectedLocal(approvedCaseRoot);
        string bin = Path.Combine(root, "bin");
        string temp = Path.Combine(root, "temp");
        string exe = Path.Combine(bin, "protected-app-session-v1.exe");
        string dll = Path.Combine(bin, "wang_embed.dll");
        string input = ProtectedInputPath(root, resume);
        string mode = resume ? "resume" : "transition";
        string windows = ProtectedLocal(approvedWindowsDirectory);
        using var heldRoot = ProtectedDir(root);
        using var heldBin = ProtectedDir(bin);
        using var heldTemp = ProtectedDir(temp);
        using var executable = new ProtectedPinned(exe, exeSha256, 1024 * 1024, false, resume, 0);
        using var library = new ProtectedPinned(dll, dllSha256, 64 * 1024 * 1024, false, resume, 0);
        using var heldInput = new ProtectedPinned(input, inputSha256, ProtectedCInputCap, true, resume, inputBytes);
        ProtectedNeed(heldInput.Identity == inputIdentity, "prepared input identity changed");
        using (var entries = Directory.EnumerateFileSystemEntries(bin).GetEnumerator()) {
            int count = 0;
            while (entries.MoveNext()) {
                ++count;
                ProtectedNeed(count <= 2 && (entries.Current == exe || entries.Current == dll), "unapproved binary sibling");
            }
            ProtectedNeed(count == 2, "missing isolated sibling");
        }
        using var group = new WangResumableJob();
        ProtectedNeed(QueryProtectedLimits(group.job, 9, out var limits, Marshal.SizeOf<ExtendedLimits>(), IntPtr.Zero)
            && limits.Flags == 0x2008 && limits.MaxProcesses == 1 && group.Active == 0, "not the approved empty Cap1 Job");
        string env = "PATH=\0SYSTEMROOT=" + windows + "\0TEMP=" + temp + "\0TMP=" + temp + "\0WINDIR=" + windows + "\0\0";
        var watch = Stopwatch.StartNew();
        SafeProcessHandle process = null;
        SafeFileHandle thread = null, readOut = null, writeOut = null, readErr = null, writeErr = null;
        Task<byte[]> drainOut = null, drainErr = null;
        bool natural = false;
        try {
            ProtectedNeed(CreatePipe(out readOut, out writeOut, IntPtr.Zero, 0), "stdout pipe refused");
            ProtectedNeed(CreatePipe(out readErr, out writeErr, IntPtr.Zero, 0), "stderr pipe refused");
            ProtectedProcessInfo pi;
            using (var fresh = heldInput.OpenFreshInput()) {
                pi = ProtectedCreate(group.job, exe, bin, mode, env, fresh, writeOut, writeErr);
            }
            process = new SafeProcessHandle(pi.Process, true);
            thread = new SafeFileHandle(pi.Thread, true);
            writeOut.Dispose(); writeErr.Dispose();
            ProtectedNeed(pi.Pid != 0 && GetProcessId(process) == pi.Pid
                && Image(process) == exe && IsProcessInJob(process, group.job, out var belongs) && belongs
                && group.Active == 1 && WaitForSingleObject(process, 0) == 258, "wrong suspended process identity");
            ProtectedNeed(GetProcessTimes(process, out var created, out _, out _, out _) && created > 0, "missing process time");
            string createdUtc = DateTime.FromFileTimeUtc(created).ToString("yyyy-MM-ddTHH:mm:ss.fffffffZ",
                System.Globalization.CultureInfo.InvariantCulture);
            drainOut = Task.Run(() => ProtectedDrain(readOut));
            drainErr = Task.Run(() => ProtectedDrain(readErr));
            ProtectedNeed(ProtectedLeft(watch) != 0 && ResumeThread(thread) == 1, "wrong prior suspension count");
            thread.Dispose();
            ProtectedNeed(WaitForSingleObject(process, ProtectedLeft(watch)) == 0
                && GetExitCodeProcess(process, out var code) && code == 0, "child failed or exceeded the deadline");
            uint activeAtExit = group.Active;
            ProtectedNeed(Task.WaitAll(new Task[] { drainOut, drainErr }, (int)ProtectedLeft(watch)), "pipe EOF deadline");
            byte[] stdout = drainOut.GetAwaiter().GetResult();
            byte[] stderr = drainErr.GetAwaiter().GetResult();
            ProtectedNeed(stderr.Length == 0, "unexpected diagnostics");
            byte[] record = ProtectedResultRecord(stdout, resume);
            while (group.Active != 0 && ProtectedLeft(watch) != 0) Thread.Sleep(10);
            ProtectedNeed(group.Active == 0, "Job did not retire without cleanup");
            natural = true;
            return new ProtectedCResult {
                Pid = pi.Pid, Exit = 0, ActiveAtExit = activeAtExit, ActiveFinal = 0,
                Role = mode, CreatedUtc = createdUtc, ImageSha256 = executable.Digest,
                InputSha256 = heldInput.Digest, InputIdentity = heldInput.Identity, InputBytes = heldInput.Bytes,
                ImageIdentity = executable.Identity, DllIdentity = library.Identity,
                StdoutSha256 = ProtectedSha(stdout), StderrSha256 = ProtectedSha(stderr), TransitionRecord = record,
                BeforeExecution = true, StdoutEof = true, StderrEof = true, Reaped = true, Natural = true,
            };
        } catch {
            // Preserve no raw output or exception bytes in the failure that
            // escapes to the outer coordinator. Only touch the original Job.
            throw new IOException("Protected C fixture failed; no natural receipt.");
        } finally {
            writeOut?.Dispose(); writeErr?.Dispose();
            try {
                if (!natural) {
                    group.Stop(ProtectedCleanupMs);
                    if (process != null && !process.IsInvalid)
                        ProtectedNeed(WaitForSingleObject(process, ProtectedCleanupMs) == 0, "could not reap owned child");
                }
            } finally {
                readOut?.Dispose(); readErr?.Dispose();
                // A stopped Cap1 Job and closed writer ends cannot keep the
                // two readers alive; bound even failure retirement.
                var cleanupTasks = new System.Collections.Generic.List<Task>(2);
                if (drainOut != null) cleanupTasks.Add(drainOut);
                if (drainErr != null) cleanupTasks.Add(drainErr);
                try {
                    ProtectedNeed(Task.WaitAll(cleanupTasks.ToArray(), ProtectedCleanupMs), "owned stream readers not retired");
                } catch (AggregateException) { /* tasks already retired; payload stays private */ }
                finally { thread?.Dispose(); process?.Dispose(); }
            }
        }
    }
}
