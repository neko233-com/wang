// Dedicated Windows soak observer. Reuse the repository Windows Job for lifecycle;
// this file only observes handles, bounded pipes, local TCP and pinned PE bytes.
using System;
using System.Buffers.Binary;
using System.ComponentModel;
using System.Diagnostics;
using System.IO;
using System.Net;
using System.Net.Sockets;
using System.Runtime.InteropServices;
using System.Security.Cryptography;
using System.Text;
using System.Threading;
using System.Threading.Tasks;
using Microsoft.Win32.SafeHandles;

public static class WangSoakObserver {
    [DllImport("kernel32.dll", CharSet = CharSet.Unicode, SetLastError = true)]
    static extern bool QueryFullProcessImageName(SafeProcessHandle process, uint flags, StringBuilder image, ref uint size);
    [DllImport("kernel32.dll", SetLastError = true)]
    static extern bool GetProcessTimes(SafeProcessHandle process, out long created, out long exited, out long kernel, out long user);
    [DllImport("iphlpapi.dll", SetLastError = false)]
    static extern uint GetExtendedTcpTable(IntPtr table, ref uint bytes, bool order, uint family, uint tableClass, uint reserved);

    public static string Image(SafeProcessHandle process) {
        var text = new StringBuilder(32768);
        uint size = (uint)text.Capacity;
        if (!QueryFullProcessImageName(process, 0, text, ref size)) throw new Win32Exception();
        return text.ToString();
    }
    public static long StartFileTime(SafeProcessHandle process) {
        if (!GetProcessTimes(process, out long value, out _, out _, out _) || value <= 0)
            throw new Win32Exception();
        return value;
    }

    // AF_INET, TCP_TABLE_OWNER_PID_LISTENER. Keep only counts for the requested
    // port; never log other applications or inspect unrelated connections.
    public static void ListenProof(int port, int pid, bool present) {
        if (port < 1 || port > 65535 || pid <= 0) throw new ArgumentException("invalid owned listener");
        uint bytes = 0;
        if (GetExtendedTcpTable(IntPtr.Zero, ref bytes, false, 2, 3, 0) != 122 ||
            bytes < 4 || bytes > 1024 * 1024) throw new IOException("unavailable TCP owner table");
        uint cap = bytes;
        IntPtr table = Marshal.AllocHGlobal((int)cap);
        try {
            uint rc = GetExtendedTcpTable(table, ref bytes, false, 2, 3, 0);
            if (rc != 0 || bytes < 4 || bytes > cap) throw new IOException("unstable TCP owner table");
            int count = Marshal.ReadInt32(table);
            if (count < 0 || 4L + 24L * count > bytes) throw new IOException("invalid TCP owner rows");
            int matches = 0;
            int own = 0;
            for (int i = 0; i < count; i++) {
                int row = 4 + 24 * i;
                int state = Marshal.ReadInt32(table, row);
                int address = Marshal.ReadInt32(table, row + 4);
                int localPort = (Marshal.ReadByte(table, row + 8) << 8) | Marshal.ReadByte(table, row + 9);
                const int loopback = 0x0100007f;
                if (state != 2 || localPort != port || (address != 0 && address != loopback)) continue;
                matches++;
                if (address == loopback && Marshal.ReadInt32(table, row + 20) == pid) own++;
            }
            if (present ? (matches != 1 || own != 1) : matches != 0)
                throw new IOException("loopback port ownership or listener state differs");
        } finally { Marshal.FreeHGlobal(table); }
    }

    public static TcpClient Open(int port, int pid, int ms) {
        if (ms <= 0 || ms > 2000) throw new ArgumentOutOfRangeException(nameof(ms));
        ListenProof(port, pid, true);
        var client = new TcpClient(AddressFamily.InterNetwork);
        try {
            client.NoDelay = true;
            using var limit = new CancellationTokenSource(ms);
            client.ConnectAsync(IPAddress.Loopback, port, limit.Token).AsTask().GetAwaiter().GetResult();
            ListenProof(port, pid, true);
            return client;
        } catch { client.Dispose(); throw; }
    }

    public sealed class Echo {
        public readonly byte[] Sent;
        public readonly byte[] Received;
        public readonly long Microseconds;
        public Echo(byte[] sent, byte[] recv, long us) { Sent = sent; Received = recv; Microseconds = us; }
    }
    public static Echo Exchange(TcpClient client, long seq, int role, int ms) {
        if (seq < 0 || (role != 1 && role != 2) || ms <= 0 || ms > 2000)
            throw new ArgumentException("invalid fixed echo input");
        var payload = new byte[64];
        BinaryPrimitives.WriteInt64LittleEndian(payload, seq);
        payload[8] = (byte)role;
        for (int i = 9; i < payload.Length; i++) payload[i] = (byte)((seq * 13 + i * 29 + role) & 255);
        var message = new byte[68];
        BinaryPrimitives.WriteInt32LittleEndian(message, 64);
        payload.CopyTo(message, 4);
        using var limit = new CancellationTokenSource(ms);
        var stream = client.GetStream();
        long start = Stopwatch.GetTimestamp();
        stream.WriteAsync(message.AsMemory(), limit.Token).AsTask().GetAwaiter().GetResult();
        var reply = new byte[68];
        stream.ReadExactlyAsync(reply.AsMemory(0, 4), limit.Token).AsTask().GetAwaiter().GetResult();
        if (BinaryPrimitives.ReadInt32LittleEndian(reply) != 64) throw new IOException("echo length differs");
        stream.ReadExactlyAsync(reply.AsMemory(4, 64), limit.Token).AsTask().GetAwaiter().GetResult();
        var actual = reply.AsSpan(4, 64).ToArray();
        if (!CryptographicOperations.FixedTimeEquals(payload, actual)) throw new IOException("echo bytes differ");
        TimeSpan elapsed = Stopwatch.GetElapsedTime(start);
        if (elapsed.TotalMilliseconds > ms) throw new TimeoutException("echo exceeded its monotonic I/O deadline");
        return new Echo(payload, actual, Math.Max(1L, elapsed.Ticks / 10));
    }

    public sealed class Pipe {
        readonly byte[] data = new byte[16384];
        readonly object gate = new object();
        int count;
        public readonly Task Drain;
        public Pipe(Stream source, string file) {
            var destination = new FileStream(file, FileMode.CreateNew, FileAccess.Write, FileShare.Read);
            Drain = Pump(source, destination);
        }
        async Task Pump(Stream source, FileStream destination) {
            using (destination) {
                var block = new byte[1024];
                int n;
                while ((n = await source.ReadAsync(block.AsMemory()).ConfigureAwait(false)) != 0) {
                    int keep;
                    lock (gate) {
                        keep = Math.Min(data.Length - count, n);
                        Buffer.BlockCopy(block, 0, data, count, keep);
                        count += keep;
                    }
                    destination.Write(block, 0, keep);
                    if (n != keep) throw new IOException("owned pipe exceeded 16 KiB raw output cap");
                }
            }
        }
        public string[] Lines() {
            if (Drain.IsFaulted) Drain.GetAwaiter().GetResult();
            lock (gate) {
                int end = count;
                while (end > 0 && data[end - 1] != 10) end--;
                if (end == 0) return Array.Empty<string>();
                string text = new UTF8Encoding(false, true).GetString(data, 0, end);
                var rows = text.Substring(0, text.Length - 1).Split('\n');
                for (int i = 0; i < rows.Length; i++) {
                    if (rows[i].EndsWith("\r", StringComparison.Ordinal))
                        rows[i] = rows[i].Substring(0, rows[i].Length - 1);
                }
                return rows;
            }
        }
        public int Length { get { lock (gate) return count; } }
    }


    // The controller's own StopWatch checks are not a watchdog if local I/O
    // wedges. Preserve the same owning Job handle in an independent timer.
    public sealed class Deadline : IDisposable {
        readonly Action<int> stop;
        readonly Timer timer;
        volatile bool fired;
        volatile string stopError;
        public bool Fired => fired;
        public string StopError => stopError;
        public Deadline(object ownedJob, int ms) {
            if (ms <= 0 || ms > 259250000) throw new ArgumentOutOfRangeException(nameof(ms));
            var method = ownedJob.GetType().GetMethod("Stop", new[] { typeof(int) });
            if (method == null) throw new ArgumentException("unsupported owned Job");
            stop = (Action<int>)Delegate.CreateDelegate(typeof(Action<int>), ownedJob, method);
            timer = new Timer(OnExpiry, null, ms, Timeout.Infinite);
        }
        void OnExpiry(object ignored) {
            fired = true;
            try { stop(5000); }
            catch (Exception error) { stopError = error.Message; }
        }
        public void Dispose() {
            using var done = new ManualResetEvent(false);
            if (!timer.Dispose(done) || !done.WaitOne(5500)) throw new IOException("owned deadline callback did not join");
        }
    }

    // Validate the same trailer the production PE bootstrap reads. Validate the
    // file type and bound section raw ranges independently from that trailer.
    public static long PeEnd(FileStream image, bool wantDll) {
        if (image.Length < 512 || image.Length > 128L * 1024 * 1024) throw new IOException("unexpected image size");
        var header = new byte[64];
        image.Position = 0;
        image.ReadExactly(header);
        int pe = BinaryPrimitives.ReadInt32LittleEndian(header.AsSpan(60));
        if (header[0] != 'M' || header[1] != 'Z' || pe < 64 || pe > 65536 || pe + 264 > image.Length)
            throw new IOException("missing PE signature");
        image.Position = pe;
        var info = new byte[264];
        image.ReadExactly(info);
        int sections = BinaryPrimitives.ReadUInt16LittleEndian(info.AsSpan(6));
        int optional = BinaryPrimitives.ReadUInt16LittleEndian(info.AsSpan(20));
        int flags = BinaryPrimitives.ReadUInt16LittleEndian(info.AsSpan(22));
        if (BinaryPrimitives.ReadUInt32LittleEndian(info) != 0x4550 ||
            BinaryPrimitives.ReadUInt16LittleEndian(info.AsSpan(4)) != 0x8664 ||
            BinaryPrimitives.ReadUInt16LittleEndian(info.AsSpan(24)) != 0x20b ||
            sections < 1 || sections > 96 || optional < 240 || ((flags & 0x2000) != 0) != wantDll ||
            (flags & 2) == 0 || (!wantDll && BinaryPrimitives.ReadUInt16LittleEndian(info.AsSpan(92)) != 3))
            throw new IOException("not the expected Windows AMD64 PE image type");
        long end = pe + 24L + optional + 40L * sections;
        if (end > image.Length) throw new IOException("incomplete PE section table");
        image.Position = pe + 24L + optional;
        var section = new byte[40];
        for (int i = 0; i < sections; i++) {
            image.ReadExactly(section);
            long size = BinaryPrimitives.ReadUInt32LittleEndian(section.AsSpan(16));
            long offset = BinaryPrimitives.ReadUInt32LittleEndian(section.AsSpan(20));
            if (size == 0) continue;
            if (offset < pe + 24L + optional + 40L * sections || offset + size > image.Length)
                throw new IOException("PE file section crosses its actual bounds");
            end = Math.Max(end, offset + size);
        }
        image.Position = 0;
        return end;
    }
    public static string EmbeddedHost(FileStream player, FileStream dll) {
        long rawEnd = PeEnd(player, false);
        PeEnd(dll, true);
        var tail = new byte[16];
        player.Position = player.Length - tail.Length;
        player.ReadExactly(tail);
        ulong length = BinaryPrimitives.ReadUInt64LittleEndian(tail);
        if (Encoding.ASCII.GetString(tail, 8, 8) != "WANGHOST" || length != (ulong)dll.Length ||
            player.Length - 16 - dll.Length < rawEnd) throw new IOException("invalid embedded host trailer");
        player.Position = player.Length - 16 - dll.Length;
        using var digest = IncrementalHash.CreateHash(HashAlgorithmName.SHA256);
        var buf = new byte[16384];
        long left = dll.Length;
        while (left > 0) {
            int n = (int)Math.Min(left, buf.Length);
            player.ReadExactly(buf.AsSpan(0, n));
            digest.AppendData(buf, 0, n);
            left -= n;
        }
        player.Position = 0;
        return Convert.ToHexString(digest.GetHashAndReset());
    }
}
