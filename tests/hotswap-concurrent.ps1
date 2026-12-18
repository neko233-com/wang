#requires -Version 7
<#
.SYNOPSIS
  Concurrent hot-swap drill: N worker coroutines hammer the plugin business
  function while the archive is swapped v1 -> v2, then an incompatible bad
  package is rejected. Verifies no panic / no failed coroutine, in-flight old
  jobs finish the old snapshot, new jobs run the new version, hot state
  migrates, and the rejected package leaves the old module serving.

.EXAMPLE
  pwsh tests\hotswap-concurrent.ps1
  pwsh tests\hotswap-concurrent.ps1 -NoBuild
#>
param(
    [switch]$NoBuild
)

$ErrorActionPreference = 'Stop'
$repo = (Resolve-Path (Join-Path $PSScriptRoot '..')).Path
$wang = Join-Path $repo 'target\debug\wang.exe'
$hostDll = Join-Path $repo 'target\debug\wang_host.dll'
$work = Join-Path $repo 'build\hotswap-concurrent'
$plugin = Join-Path $work 'plugin.wanglib'
$outLog = Join-Path $work 'stdout.log'
$errLog = Join-Path $work 'stderr.log'

$failures = New-Object System.Collections.Generic.List[string]

function Check($condition, $label) {
    if ($condition) {
        Write-Host "[ok] $label"
    } else {
        Write-Host "[FAIL] $label" -ForegroundColor Red
        $failures.Add($label)
    }
}

function Wait-Marker($file, $pattern, $timeoutMs) {
    $deadline = (Get-Date).AddMilliseconds($timeoutMs)
    while ((Get-Date) -lt $deadline) {
        if (Test-Path $file) {
            $text = Get-Content $file -Raw -ErrorAction SilentlyContinue
            if ($null -ne $text -and $text -match $pattern) { return $true }
        }
        Start-Sleep -Milliseconds 150
    }
    return $false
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
    @{ src = 'CcV1.wang'; staged = 'cc_v1.wang'; lib = 'cc_v1.wanglib' },
    @{ src = 'CcV2.wang'; staged = 'cc_v2.wang'; lib = 'cc_v2.wanglib' },
    @{ src = 'CcBad.wang'; staged = 'cc_bad.wang'; lib = 'cc_bad.wanglib' }
)) {
    $src = Join-Path $fx $pair.staged
    Copy-Item (Join-Path $repo "examples\hotpatch\$($pair.src)") $src -Force
    $lib = Join-Path $work $pair.lib
    & $wang build-lib $src -o $lib | Out-Host
    Check (Test-Path $lib) "packed $($pair.lib)"
}

# --- 3. native AOT stub with the plugin host -------------------------------
$pluginsDir = Join-Path $work 'bin-plugins'
$stubSrc = Join-Path $fx 'stub.wang'
Copy-Item (Join-Path $repo 'examples\hotpatch\Stub.wang') $stubSrc -Force
if ($IsWindows) { throw "Windows native plugin host unavailable; use the hosted Linux reload gate" }
& $wang build $stubSrc -o $pluginsDir | Out-Host
$pluginsExe = Get-ChildItem $pluginsDir -Filter *.exe | Select-Object -First 1
Check ($null -ne $pluginsExe) 'AOT stub built with plugins'
Check (Test-Path (Join-Path $pluginsDir 'wang_host.dll')) 'plugins: wang_host.dll copied beside exe'

# --- 4. launch on v1 ---------------------------------------------------------
Copy-Item (Join-Path $work 'cc_v1.wanglib') $plugin -Force
$env:WANG_PLUGIN = $plugin

$proc = Start-Process -FilePath $pluginsExe.FullName `
    -RedirectStandardOutput $outLog -RedirectStandardError $errLog `
    -PassThru -NoNewWindow
$hostPid = $proc.Id
Write-Host "host process PID=$hostPid"

try {
    Check (Wait-Marker $outLog 'cc main v1' 5000) 'v1 running with worker coroutines'
    Start-Sleep -Milliseconds 1500

    $v1Counters = (Get-Content $outLog) |
        Where-Object { $_ -match '^cc main v1' } |
        ForEach-Object { [regex]::Match($_, 'counter=(\d+)').Groups[1].Value }
    Check ($v1Counters.Count -gt 0) 'v1 main loop accumulated hot counter'
    $v1Last = [int64]($v1Counters | Select-Object -Last 1)

    # --- 5. swap v1 -> v2 under worker load ---------------------------------
    Copy-Item (Join-Path $work 'cc_v2.wanglib') $plugin -Force
    Check (Wait-Marker $outLog 'cc main v2' 5000) 'v2 installed under concurrent load'

    $stillHost = Get-Process -Id $hostPid -ErrorAction SilentlyContinue
    Check ($null -ne $stillHost -and -not $proc.HasExited) 'process did not restart after v2 swap'

    Start-Sleep -Milliseconds 1200
    $stdout = Get-Content $outLog
    $stderr = Get-Content $errLog -Raw

    $v2Counters = $stdout |
        Where-Object { $_ -match '^cc main v2' } |
        ForEach-Object { [regex]::Match($_, 'counter=(\d+)').Groups[1].Value }
    Check ($v2Counters.Count -gt 0) 'v2 main loop serving'
    $v2First = [int64]($v2Counters | Select-Object -First 1)
    Check ($v2First -gt $v1Last) "hot counter migrated: v2 first=$v2First after v1 last=$v1Last"

    $v1Workers = ($stdout | Where-Object { $_ -match 'cc-v1' }).Count
    $v2Workers = ($stdout | Where-Object { $_ -match 'cc-v2' }).Count
    Write-Host "worker jobs: v1=$v1Workers v2=$v2Workers"
    Check ($v1Workers -gt 0) 'in-flight v1 jobs finished the old snapshot'
    Check ($v2Workers -gt 0) 'new jobs submitted after swap run v2 code'

    Check ($stderr -notmatch 'coroutine panicked') 'no coroutine panic'
    Check ($stderr -notmatch 'coroutine .* failed') 'no failed coroutine'
    Check ($stderr -notmatch 'runtime error') 'no runtime error'
    Check ($stderr -match 'unload old \+ install new: cc_v2') 'stderr logs v2 install'

    # --- 6. swap bad under load: reject and keep v2 serving -----------------
    Copy-Item (Join-Path $work 'cc_bad.wanglib') $plugin -Force
    Start-Sleep -Milliseconds 1200

    $stderr = Get-Content $errLog -Raw
    $stdout = Get-Content $outLog
    Check ($stderr -match 'hot-swap rejected:.*hp') 'rejection diagnostic names room.hp'
    Check ($stderr -match 'old module kept serving') 'rollback note printed'
    Check (-not ($stdout -match '^cc-bad$')) 'incompatible package never executed'
    Check (($stdout | Where-Object { $_ -match '^cc main v2' }).Count -gt 0) 'v2 keeps serving after rejection'

    $stillHost = Get-Process -Id $hostPid -ErrorAction SilentlyContinue
    Check ($null -ne $stillHost -and -not $proc.HasExited) 'process still alive after rejected swap'
}
finally {
    if (-not $proc.HasExited) { Stop-Process -Id $hostPid -Force -ErrorAction SilentlyContinue }
    Remove-Item Env:\WANG_PLUGIN -ErrorAction SilentlyContinue
}

Write-Host ''
if ($failures.Count -eq 0) {
    Write-Host 'PASS: hotswap concurrent drill green' -ForegroundColor Green
    exit 0
} else {
    Write-Host ("FAIL: {0} check(s) failed" -f $failures.Count) -ForegroundColor Red
    $failures | ForEach-Object { Write-Host "  - $_" }
    exit 1
}
