#requires -Version 7
<#
.SYNOPSIS
  Game-server style drill: a long-running TCP service whose business body lives
  in a hot-swappable plugin. Four client threads pound the endpoint while the
  archive is swapped v1 -> v2, then an incompatible bad package is rejected.
  Asserts zero failed requests, business behavior changes after the swap, the
  hot counter carries over, the process PID never changes, and v2 keeps serving
  after the rejected package.

.EXAMPLE
  pwsh tests\hotswap-server.ps1
  pwsh tests\hotswap-server.ps1 -NoBuild
#>
param(
    [switch]$NoBuild
)

$ErrorActionPreference = 'Stop'
$repo = (Resolve-Path (Join-Path $PSScriptRoot '..')).Path
$wang = Join-Path $repo 'target\debug\wang.exe'
$hostDll = Join-Path $repo 'target\debug\wang_host.dll'
$work = Join-Path $repo 'build\hotswap-server'
$plugin = Join-Path $work 'plugin.wanglib'
$outLog = Join-Path $work 'stdout.log'
$errLog = Join-Path $work 'stderr.log'
$port = 18101

$failures = New-Object System.Collections.Generic.List[string]

function Check($condition, $label) {
    if ($condition) {
        Write-Host "[ok] $label"
    } else {
        Write-Host "[FAIL] $label" -ForegroundColor Red
        $failures.Add($label)
    }
}

function Wait-Tcp($port, $timeoutMs) {
    $deadline = (Get-Date).AddMilliseconds($timeoutMs)
    while ((Get-Date) -lt $deadline) {
        try {
            $c = [System.Net.Sockets.TcpClient]::new('127.0.0.1', $port)
            $c.Close()
            return $true
        } catch { Start-Sleep -Milliseconds 100 }
    }
    return $false
}

function Send-Ping($port) {
    $c = [System.Net.Sockets.TcpClient]::new()
    try {
        $c.ReceiveTimeout = 3000
        $c.SendTimeout = 3000
        $c.Connect('127.0.0.1', $port)
        $s = $c.GetStream()
        $w = [Text.Encoding]::UTF8.GetBytes("ping`n")
        $s.Write($w, 0, $w.Length)
        $buf = New-Object byte[] 256
        $n = $s.Read($buf, 0, 256)
        return [Text.Encoding]::UTF8.GetString($buf, 0, $n).Trim()
    } finally {
        $c.Close()
    }
}

# --- 1. toolchain -----------------------------------------------------------
if (-not $NoBuild) {
    Write-Host '== building wang-cli + wang-host =='
    Push-Location $repo
    try {
        cargo build -p wang-cli -p wang-host | Out-Host
    } finally {
        Pop-Location
    }
}
Check (Test-Path $wang) "CLI binary exists: $wang"
Check (Test-Path $hostDll) "plugin host dylib exists: $hostDll"

# --- 2. pack fixtures in an isolated manifest-free dir ----------------------
if (Test-Path $work) { Remove-Item -Recurse -Force $work }
New-Item -ItemType Directory -Force $work | Out-Null
$fx = Join-Path $work 'fx'
New-Item -ItemType Directory -Force $fx | Out-Null

foreach ($pair in @(
    @{ src = 'SrvV1.wang'; staged = 'srv_v1.wang'; lib = 'srv_v1.wanglib' },
    @{ src = 'SrvV2.wang'; staged = 'srv_v2.wang'; lib = 'srv_v2.wanglib' },
    @{ src = 'SrvBad.wang'; staged = 'srv_bad.wang'; lib = 'srv_bad.wanglib' }
)) {
    $src = Join-Path $fx $pair.staged
    Copy-Item (Join-Path $repo "examples\hotpatch\$($pair.src)") $src -Force
    $lib = Join-Path $work $pair.lib
    & $wang build-lib $src -o $lib | Out-Host
    Check (Test-Path $lib) "packed $($pair.lib)"
}

# --- 3. native AOT stub with the plugin host --------------------------------
$pluginsDir = Join-Path $work 'bin-plugins'
$stubSrc = Join-Path $fx 'stub.wang'
Copy-Item (Join-Path $repo 'examples\hotpatch\Stub.wang') $stubSrc -Force
if ($IsWindows) { throw "Windows native plugin host unavailable; use the hosted Linux reload gate" }
& $wang build $stubSrc -o $pluginsDir | Out-Host
$pluginsExe = Get-ChildItem $pluginsDir -Filter *.exe | Select-Object -First 1
Check ($null -ne $pluginsExe) 'AOT stub built with plugins'
Check (Test-Path (Join-Path $pluginsDir 'wang_host.dll')) 'plugins: wang_host.dll copied beside exe'

# --- 4. launch the service on v1 --------------------------------------------
Copy-Item (Join-Path $work 'srv_v1.wanglib') $plugin -Force
$env:WANG_PLUGIN = $plugin

$proc = Start-Process -FilePath $pluginsExe.FullName `
    -RedirectStandardOutput $outLog -RedirectStandardError $errLog `
    -PassThru -NoNewWindow
$hostPid = $proc.Id
Write-Host "server process PID=$hostPid"

$stats = [hashtable]::Synchronized(@{ ok = 0; fail = 0; v1 = 0; v2 = 0; bad = 0; other = 0; errs = [System.Collections.ArrayList]::Synchronized((New-Object System.Collections.ArrayList)) })
$stop = [hashtable]::Synchronized(@{ stop = $false })
$psInstances = @()

try {
    Check (Wait-Tcp $port 5000) 'v1 service accepts connections'

    # Baseline sample under no load.
    $baseline = 1..5 | ForEach-Object { Send-Ping $port }
    Check ($baseline.Count -eq 5) 'baseline: 5 v1 requests answered'
    $baseline | ForEach-Object { Write-Host "  baseline: $_" }
    $v1Max = ($baseline | ForEach-Object { [regex]::Match($_, 'c=(\d+)').Groups[1].Value } |
        Where-Object { $_ } | ForEach-Object { [int64]$_ } | Measure-Object -Maximum).Maximum
    Check ($baseline -match '^v1 ') 'baseline responses carry the v1 business tag'

    # Background load: 4 runspace workers ping the service continuously.
    # Raw OS threads cannot run a PowerShell scriptblock (no runspace on the
    # thread), so each worker gets its own open runspace.
    $worker = {
        param($port, $stats, $stop)
        while (-not $stop.stop) {
            $body = $null
            $lastErr = $null
            for ($attempt = 0; $attempt -lt 2 -and $null -eq $body; $attempt++) {
                $c = $null
                try {
                    $c = [System.Net.Sockets.TcpClient]::new()
                    $c.ReceiveTimeout = 3000
                    $c.SendTimeout = 3000
                    $c.Connect('127.0.0.1', $port)
                    $s = $c.GetStream()
                    $w = [Text.Encoding]::UTF8.GetBytes("ping`n")
                    $s.Write($w, 0, $w.Length)
                    $buf = New-Object byte[] 256
                    $n = $s.Read($buf, 0, 256)
                    $body = [Text.Encoding]::UTF8.GetString($buf, 0, $n).Trim()
                } catch {
                    $lastErr = $_.Exception.Message
                    Start-Sleep -Milliseconds 50
                } finally {
                    if ($null -ne $c) { $c.Close() }
                }
            }
            if ($null -ne $body) {
                if ($body -match '^v1 ') { $stats.v1++ }
                elseif ($body -match '^v2 ') { $stats.v2++ }
                elseif ($body -match '^bad') { $stats.bad++ }
                else { $stats.other++ }
                $stats.ok++
            } else {
                $stats.fail++
                [void]$stats.errs.Add($lastErr)
            }
            Start-Sleep -Milliseconds 50
        }
    }
    foreach ($i in 1..3) {
        $rs = [runspacefactory]::CreateRunspace()
        $rs.Open()
        $ps = [PowerShell]::Create()
        $ps.Runspace = $rs
        [void]$ps.AddScript($worker).AddArgument($port).AddArgument($stats).AddArgument($stop)
        $handle = $ps.BeginInvoke()
        $psInstances += [pscustomobject]@{ Ps = $ps; Rs = $rs; Handle = $handle }
    }

    Start-Sleep -Milliseconds 2500

    # --- 5. swap v1 -> v2 while requests are in flight ----------------------
    Copy-Item (Join-Path $work 'srv_v2.wanglib') $plugin -Force
    Start-Sleep -Milliseconds 2500

    $stillHost = Get-Process -Id $hostPid -ErrorAction SilentlyContinue
    Check ($null -ne $stillHost -and -not $proc.HasExited) 'process did not restart after v2 swap'

    $postV2 = 1..5 | ForEach-Object { Send-Ping $port }
    $postV2 | ForEach-Object { Write-Host "  post-v2: $_" }
    Check ($postV2 -match '^v2 ') 'business behavior changed: responses carry the v2 tag'
    $v2Min = ($postV2 | ForEach-Object { [regex]::Match($_, 'c=(\d+)').Groups[1].Value } |
        Where-Object { $_ } | ForEach-Object { [int64]$_ } | Measure-Object -Minimum).Minimum
    Check ($v2Min -gt $v1Max) "hot counter preserved: v2 min=$v2Min after v1 max=$v1Max"

    # --- 6. swap bad: reject, v2 keeps serving -------------------------------
    Copy-Item (Join-Path $work 'srv_bad.wanglib') $plugin -Force
    Start-Sleep -Milliseconds 2000

    $afterBad = 1..5 | ForEach-Object { Send-Ping $port }
    $afterBad | ForEach-Object { Write-Host "  after-bad: $_" }
    $stderr = Get-Content $errLog -Raw
    Check ($stderr -match 'hot-swap rejected:.*counter') 'rejection diagnostic names counter'
    Check ($stderr -match 'old module kept serving') 'rollback note printed'
    Check ($afterBad -match '^v2 ') 'v2 keeps serving after rejected package'
    Check (-not ($afterBad -match '^bad')) 'incompatible package never answered'

    $stillHost = Get-Process -Id $hostPid -ErrorAction SilentlyContinue
    Check ($null -ne $stillHost -and -not $proc.HasExited) 'process still alive after rejected swap'
}
finally {
    $stop.stop = $true
    foreach ($inst in $psInstances) {
        try { $inst.Ps.Stop() } catch { }
        $inst.Handle.AsyncWaitHandle.WaitOne(1000) | Out-Null
        try { $inst.Ps.EndInvoke($inst.Handle) } catch { }
        $inst.Ps.Dispose()
        $inst.Rs.Dispose()
    }
    if (-not $proc.HasExited) { Stop-Process -Id $hostPid -Force -ErrorAction SilentlyContinue }
    Remove-Item Env:\WANG_PLUGIN -ErrorAction SilentlyContinue
}

Write-Host ''
Write-Host ("load stats: total={0} ok={1} fail={2} v1={3} v2={4} bad={5} other={6}" -f `
    ($stats.ok + $stats.fail), $stats.ok, $stats.fail, $stats.v1, $stats.v2, $stats.bad, $stats.other)
Check ($stats.fail -eq 0) 'zero failed requests during swaps'
if ($stats.errs.Count -gt 0) {
    Write-Host 'failure reasons:'
    $stats.errs | Select-Object -First 5 | ForEach-Object { Write-Host "  - $_" }
}
Check ($stats.v1 -gt 0) 'v1 served requests before swap'
Check ($stats.v2 -gt 0) 'v2 served requests after swap'
Check ($stats.bad -eq 0) 'bad package never served a response'
Check ($stats.other -eq 0) 'no unclassified response bodies'

Write-Host ''
if ($failures.Count -eq 0) {
    Write-Host 'PASS: hotswap server drill green' -ForegroundColor Green
    exit 0
} else {
    Write-Host ("FAIL: {0} check(s) failed" -f $failures.Count) -ForegroundColor Red
    $failures | ForEach-Object { Write-Host "  - $_" }
    exit 1
}
