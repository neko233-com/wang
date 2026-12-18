#requires -Version 7
<#
.SYNOPSIS
  End-to-end hot-swap smoke: v1 -> v2 schema migration, then incompatible v3
  rejection with rollback. Drives a native AOT stub through the WANG_PLUGIN
  host (wang_host.dll), so the plugin swaps in-process without restarting.

.EXAMPLE
  pwsh tests\hotswap-smoke.ps1
  pwsh tests\hotswap-smoke.ps1 -NoBuild
#>
param(
    [switch]$NoBuild
)

$ErrorActionPreference = 'Stop'
$repo = (Resolve-Path (Join-Path $PSScriptRoot '..')).Path
$wang = Join-Path $repo 'target\debug\wang.exe'
$hostDll = Join-Path $repo 'target\debug\wang_host.dll'
$work = Join-Path $repo 'build\hotswap-smoke'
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

# Rewrite a packed archive's JSON header: keep the 8-byte magic prefix, replace
# the `required` capability set and the baked `[modules]` policy snapshot.
function Patch-GateHeader($lib, $required, $allow) {
    $bytes = [IO.File]::ReadAllBytes($lib)
    $jsonText = [Text.Encoding]::UTF8.GetString($bytes, 8, $bytes.Length - 8)
    $header = $jsonText | ConvertFrom-Json
    $out = [ordered]@{
        format   = $header.format
        abi      = $header.abi
        name     = $header.name
        version  = $header.version
        entry    = $header.entry
        target   = $header.target
        files    = $header.files
        links    = $header.links
        required = @($required)
        policy   = [ordered]@{
            allow    = @($allow)
            deny     = @()
            profiles = [ordered]@{}
        }
    }
    $outJson = ($out | ConvertTo-Json -Depth 20 -Compress)
    $outBytes = [Text.Encoding]::UTF8.GetBytes($outJson)
    $combined = New-Object byte[] (8 + $outBytes.Length)
    [Array]::Copy($bytes, 0, $combined, 0, 8)
    [Array]::Copy($outBytes, 0, $combined, 8, $outBytes.Length)
    [IO.File]::WriteAllBytes($lib, $combined)
}

function Format-Mb($bytes) {
    $mb = [math]::Max($bytes / 1MB, 0.01)
    return ('{0:N2} MB' -f [math]::Round($mb, 2))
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

# --- 2. fresh work dir, pack v1 / v2 / v3 -----------------------------------
if (Test-Path $work) { Remove-Item -Recurse -Force $work }
New-Item -ItemType Directory -Force $work | Out-Null

# Copy fixtures into an isolated manifest-free dir: the shared
# examples\hotpatch\wang.toml would otherwise attach its `hotpatch` name to
# every single-file fixture (manifest walk-up), collapsing v1/v2/bad into one
# package name. Synthetic manifest here takes the file stem instead.
$fx = Join-Path $work 'fx'
New-Item -ItemType Directory -Force $fx | Out-Null

foreach ($pair in @(
    @{ src = 'V1.wang'; staged = 'v1.wang'; lib = 'v1.wanglib' },
    @{ src = 'V2.wang'; staged = 'v2.wang'; lib = 'v2.wanglib' },
    @{ src = 'V2.wang'; staged = 'v2.wang'; lib = 'gate.wanglib' },
    @{ src = 'Bad.wang'; staged = 'bad.wang'; lib = 'bad.wanglib' }
)) {
    $src = Join-Path $fx $pair.staged
    Copy-Item (Join-Path $repo "examples\hotpatch\$($pair.src)") $src -Force
    $lib = Join-Path $work $pair.lib
    & $wang build-lib $src -o $lib | Out-Host
    Check (Test-Path $lib) "packed $($pair.lib)"
}

# Rewrite the gate archive header: it declares a required module `gpu` while
# the baked policy allow-lists only `core`. This simulates a v2 plugin that
# depends on a capability the host profile withholds.
$gateLib = Join-Path $work 'gate.wanglib'
Patch-GateHeader $gateLib @('gpu') @('core')

# --- 3. native AOT stub: plugins on vs --no-plugins -------------------------
$pluginsDir = Join-Path $work 'bin-plugins'
$nopluginsDir = Join-Path $work 'bin-noplugins'
$stubSrc = Join-Path $fx 'stub.wang'
Copy-Item (Join-Path $repo 'examples\hotpatch\Stub.wang') $stubSrc -Force
if ($IsWindows) { throw "Windows native plugin host unavailable; use the hosted Linux reload gate" }
& $wang build $stubSrc -o $pluginsDir | Out-Host
& $wang build $stubSrc -o $nopluginsDir --no-plugins | Out-Host

$pluginsExe = Get-ChildItem $pluginsDir -Filter *.exe | Select-Object -First 1
$nopluginsExe = Get-ChildItem $nopluginsDir -Filter *.exe | Select-Object -First 1
Check ($null -ne $pluginsExe) 'AOT stub built with plugins'
Check ($null -ne $nopluginsExe) 'AOT stub built with --no-plugins'
Check (Test-Path (Join-Path $pluginsDir 'wang_host.dll')) 'plugins: wang_host.dll copied beside exe'
Check (-not (Test-Path (Join-Path $nopluginsDir 'wang_host.dll'))) 'no-plugins: wang_host.dll absent'

$pluginsDll = Get-ChildItem $pluginsDir -Filter 'wang_host.dll' | Select-Object -First 1
$pluginsExeMb = if ($pluginsExe) { Format-Mb $pluginsExe.Length } else { '0.01 MB' }
$pluginsDllMb = if ($pluginsDll) { Format-Mb $pluginsDll.Length } else { '0.01 MB' }
$nopluginsExeMb = if ($nopluginsExe) { Format-Mb $nopluginsExe.Length } else { '0.01 MB' }
Write-Host ("size: plugins exe={0} host={1} total={2}" -f $pluginsExeMb, $pluginsDllMb, (Format-Mb ($pluginsExe.Length + $pluginsDll.Length)))
Write-Host ("size: no-plugins exe={0} total={1}" -f $nopluginsExeMb, $nopluginsExeMb)

# --- 4. launch the host process on v1 ---------------------------------------
Copy-Item (Join-Path $work 'v1.wanglib') $plugin -Force
$env:WANG_PLUGIN = $plugin

$proc = Start-Process -FilePath $pluginsExe.FullName `
    -RedirectStandardOutput $outLog -RedirectStandardError $errLog `
    -PassThru -NoNewWindow
$hostPid = $proc.Id
Write-Host "host process PID=$hostPid"

try {
    Check (Wait-Marker $outLog 'v1 c=1 hp=105 owner=neko label=v1-room' 5000) 'v1 loaded and accumulating state'
    Start-Sleep -Milliseconds 400
    Check (-not $proc.HasExited) 'v1 host process alive before swap'

    # --- 5. swap in v2: field-level migration -------------------------------
    Copy-Item (Join-Path $work 'v2.wanglib') $plugin -Force
    Check (Wait-Marker $outLog 'v2 c=\d+ hp=\d+ level=3 label=v2-room extra=7' 5000) `
        'v2 installed: new field level=3 (@default), reimplemented label, new extra()'

    $stillHost = Get-Process -Id $hostPid -ErrorAction SilentlyContinue
    Check ($null -ne $stillHost -and -not $proc.HasExited) 'process did not restart after v2 swap'

    $stdout = Get-Content $outLog -Raw
    $stderr = Get-Content $errLog -Raw
    Check ($stdout -match 'level=3') 'v2 state carries new field level'
    $v2Lines = (Get-Content $outLog) | Where-Object { $_ -match '^v2 ' }
    Check (-not ($v2Lines -match 'owner=')) 'v2 dropped field owner is gone from v2 output'
    Check ($stderr -match 'dropped field owner') 'stderr logs: dropped field owner'
    Check ($stderr -match 'queued replacement: v2') 'stderr logs: v2 queued; successful installation confirmed by v2 output'

    # --- 5b. swap in an archive requesting a banned capability: reject -------
    Copy-Item (Join-Path $work 'gate.wanglib') $plugin -Force
    Start-Sleep -Milliseconds 1200

    $stderr = Get-Content $errLog -Raw
    Check ($stderr -match 'hot-swap rejected:.*module gpu not allowed') 'capability gate rejects banned module'
    Check ($stderr -match 'profile default') 'gate diagnostic names the profile'

    $stdout = Get-Content $outLog -Raw
    Check ($stdout -match 'v2 c=\d+ hp=\d+ level=3 label=v2-room extra=7') 'v2 keeps serving after capability rejection'

    # --- 6. swap in incompatible v3: reject and roll back --------------------
    $badStdoutBefore = (Get-Content $outLog).Count
    Copy-Item (Join-Path $work 'bad.wanglib') $plugin -Force
    Start-Sleep -Milliseconds 1200

    $stderr = Get-Content $errLog -Raw
    Check ($stderr -match 'hot-swap rejected:.*room\.hp') 'rejection diagnostic names field room.hp'
    Check ($stderr -match 'expected string, found int') 'rejection diagnostic gives expected vs found types'
    Check ($stderr -match 'old module kept serving') 'rollback note printed'

    $stdout = Get-Content $outLog -Raw
    Check ($stdout -notmatch '(?m)^bad$') 'incompatible package never executed'
    Check ($stdout -match 'v2 c=\d+ hp=\d+ level=3 label=v2-room extra=7') 'v2 module kept serving after rejection'

    $stillHost = Get-Process -Id $hostPid -ErrorAction SilentlyContinue
    Check ($null -ne $stillHost -and -not $proc.HasExited) 'process still alive after rejected swap'
}
finally {
    if (-not $proc.HasExited) { Stop-Process -Id $hostPid -Force -ErrorAction SilentlyContinue }
    Remove-Item Env:\WANG_PLUGIN -ErrorAction SilentlyContinue
}

Write-Host ''
if ($failures.Count -eq 0) {
    Write-Host 'PASS: hotswap smoke green' -ForegroundColor Green
    exit 0
} else {
    Write-Host ("FAIL: {0} check(s) failed" -f $failures.Count) -ForegroundColor Red
    $failures | ForEach-Object { Write-Host "  - $_" }
    exit 1
}
