# Load harness for the Wang threaded echo server (examples/server_load_target.wang).
#
# Usage:
#   .\scripts\server_load.ps1 -Connections 1000 -PerConn 20
#   .\scripts\server_load.ps1 -Stability -Connections 10000 -DurationSec 60
#
# Metrics: QPS, P50/P99 (us), server RSS (MB, 2 decimals); stability reports
# peak RSS, connection drops and error count. Numbers are taken from the debug
# interpreter process on loopback; they reflect the thread model + dispatch
# overhead, not the kernel loopback ceiling.

param(
    [int]$Connections = 1000,
    [int]$PerConn = 20,
    [int]$DurationSec = 60,
    [switch]$Stability,
    [string]$TargetHost = "127.0.0.1",
    [int]$Port = 18777
)

$ErrorActionPreference = "Stop"

$csharp = @"
using System;
using System.Collections.Concurrent;
using System.Collections.Generic;
using System.Diagnostics;
using System.Net.Sockets;
using System.Threading;
using System.Threading.Tasks;

public static class ServerLoad
{
    static void ReadExact(NetworkStream s, byte[] buf, int n)
    {
        int off = 0;
        while (off < n)
        {
            int r = s.Read(buf, off, n - off);
            if (r <= 0) throw new Exception("closed");
            off += r;
        }
    }

    static void WriteFrame(NetworkStream s, byte[] payload)
    {
        var len = BitConverter.GetBytes((uint)payload.Length);
        s.Write(len, 0, 4);
        s.Write(payload, 0, payload.Length);
    }

    static byte[] ReadFrame(NetworkStream s)
    {
        var h = new byte[4];
        ReadExact(s, h, 4);
        int n = BitConverter.ToInt32(h, 0);
        var p = new byte[n];
        ReadExact(s, p, n);
        return p;
    }

    public static string Echo(string host, int port, int conns, int perConn,
        out long requests, out long errors, out double rssMb, int serverPid)
    {
        var lat = new ConcurrentBag<long>();
        long req = 0, err = 0;
        var payload = new byte[64];
        for (int i = 0; i < payload.Length; i++) payload[i] = (byte)(i % 94 + 32);

        var tasks = new List<Task>();
        var sw = Stopwatch.StartNew();
        for (int c = 0; c < conns; c++)
        {
            tasks.Add(Task.Run(() =>
            {
                try
                {
                    var cli = new TcpClient(host, port);
                    var st = cli.GetStream();
                    for (int k = 0; k < perConn; k++)
                    {
                        var t0 = Stopwatch.GetTimestamp();
                        WriteFrame(st, payload);
                        var reply = ReadFrame(st);
                        var t1 = Stopwatch.GetTimestamp();
                        lat.Add((t1 - t0) * 1_000_000L / Stopwatch.Frequency);
                        Interlocked.Increment(ref req);
                    }
                    cli.Close();
                }
                catch { Interlocked.Increment(ref err); }
            }));
        }
        Task.WaitAll(tasks.ToArray());
        sw.Stop();

        requests = req; errors = err;
        try { rssMb = Process.GetProcessById(serverPid).WorkingSet64 / 1048576.0; }
        catch { rssMb = -1; }

        var arr = lat.ToArray();
        Array.Sort(arr);
        long p50 = arr[arr.Length / 2];
        long p99 = arr[(arr.Length * 99) / 100];
        double qps = sw.Elapsed.TotalSeconds > 0 ? req / sw.Elapsed.TotalSeconds : 0;
        return string.Format("qps={0:F0} p50={1}us p99={2}us rss={3:F2}MB samples={4} errors={5} elapsed={6:F2}s",
            qps, p50, p99, rssMb, arr.Length, err, sw.Elapsed.TotalSeconds);
    }

    public static string Stability(string host, int port, int conns, int durationSec,
        out long errors, out double peakRssMb, out int drops, int serverPid)
    {
        var clients = new List<TcpClient>();
        var streams = new List<NetworkStream>();
        long err = 0;
        int connected = 0;
        double peak = 0;
        var payload = new byte[64];

        for (int c = 0; c < conns; c++)
        {
            try
            {
                var cli = new TcpClient();
                cli.Connect(host, port);
                clients.Add(cli);
                streams.Add(cli.GetStream());
                connected++;
            }
            catch { Interlocked.Increment(ref err); }
        }

        var stop = Stopwatch.StartNew();
        while (stop.Elapsed.TotalSeconds < durationSec)
        {
            try { peak = Math.Max(peak, Process.GetProcessById(serverPid).WorkingSet64 / 1048576.0); } catch {}
            Thread.Sleep(1000);
        }

        // Count drops: streams that failed a lightweight keepalive ping.
        int drop = 0;
        for (int i = 0; i < streams.Count; i++)
        {
            try
            {
                WriteFrame(streams[i], payload);
                ReadFrame(streams[i]);
            }
            catch { drop++; }
        }

        foreach (var cli in clients) { try { cli.Close(); } catch {} }
        errors = err; peakRssMb = peak; drops = drop;
        return string.Format("connected={0}/{1} drops={2} errors={3} peak-rss={4:F2}MB held={5}s",
            connected, conns, drop, err, peak, durationSec);
    }
}
"@

Add-Type -TypeDefinition $csharp -Language CSharp

$repo = Split-Path -Parent $PSScriptRoot
$exe = Join-Path $repo "target\debug\wang.exe"
$target = Join-Path $repo "examples\server_load_target.wang"

if (-not (Test-Path $exe)) { throw "missing $exe; build the CLI first" }

$proc = Start-Process -FilePath $exe -ArgumentList "run", $target -PassThru -NoNewWindow -RedirectStandardOutput "$env:TEMP\wang-server-load.out" -RedirectStandardError "$env:TEMP\wang-server-load.err"

try {
    # Wait for the listener to come up.
    $ready = $false
    for ($i = 0; $i -lt 30; $i++) {
        Start-Sleep -Milliseconds 300
        try {
            $probe = New-Object Net.Sockets.TcpClient
            $probe.Connect($TargetHost, $Port)
            $probe.Close()
            $ready = $true
            break
        } catch {}
    }
    if (-not $ready) { throw "server did not listen on ${TargetHost}:${Port}" }

    if ($Stability) {
        $err = 0; $rss = 0.0; $drops = 0
        $line = [ServerLoad]::Stability($TargetHost, $Port, $Connections, $DurationSec, [ref]$err, [ref]$rss, [ref]$drops, $proc.Id)
        Write-Output $line
    } else {
        $req = 0; $err = 0; $rss = 0.0
        $line = [ServerLoad]::Echo($TargetHost, $Port, $Connections, $PerConn, [ref]$req, [ref]$err, [ref]$rss, $proc.Id)
        Write-Output $line
    }
}
finally {
    if (-not $proc.HasExited) { Stop-Process -Id $proc.Id -Force }
}
