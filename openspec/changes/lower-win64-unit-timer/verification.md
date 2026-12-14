# Focused evidence

On FOSHAN at the isolated d0bed02 baseline, one private C11 x64 run with MSVC 14.44.35207 exited 0 (PID 39948, assigned to an unnamed Job, empty stderr, Job closed, owned_live=0). Local executable SHA-256: EC431796D627AE0FF1579224725180F447B7BE029A13212C7023DC5ADD1D18FB.

This tests the freestanding scheduler directly with a substitute generated callback. Real timers and threads cover terminal-before-registration, a dormant wait, opposite cancellation directions, repeated admission, a child after parent unlink, ordinary Task and invalid shape refusals, delays -1/60001, deadline capacity 256+1, and the final unjoined 40 ms observer. Code 3 uses a controlled CreateEventA failure. No production failure injection. At drain there are no outstanding workers, dormant tickets, timer nodes, signals or service handles. The arena allocation balance equals only process-lifetime handled task records. The private Task record is still 152 bytes on Win64.

## Private reproduction

From the project root, in pwsh 7:

```powershell
$ErrorActionPreference = 'Stop'
$vs=Join-Path ([Environment]::GetFolderPath('ProgramFiles')) 'Microsoft Visual Studio\2022\Community\Common7\Tools\Launch-VsDevShell.ps1'
& $vs -Arch amd64 -HostArch amd64 -SkipAutomaticLocation | Out-Null
(Get-Command cl.exe).Source
$dest = [IO.Directory]::CreateDirectory((Join-Path $PWD ('build/unit-timer/' + [guid]::NewGuid().ToString('N')))).FullName
$exe = Join-Path $dest 'unit-timer.exe'
cl.exe /nologo /O2 /Gy /Gw /GS- /Zl /Brepro /TC /std:c11 "/Fo$dest\unit-timer.obj" "/Fe$exe" crates/wang-aot/tests/fixtures/windows_unit_timer.c /link /NODEFAULTLIB /ENTRY:mainCRTStartup /SUBSYSTEM:CONSOLE /OPT:REF kernel32.lib libvcruntime.lib libcmt.lib
if ($LASTEXITCODE) { throw 'Probe build failed' }
$info = [Diagnostics.ProcessStartInfo]::new($exe)
$info.UseShellExecute = $false
$info.CreateNoWindow = $true
$info.RedirectStandardError = $true
[void]$info.Environment.Remove('WANG_AOT_MEMSTATS')
Add-Type -Name Probe -Namespace WangPrivate -MemberDefinition '
[System.Runtime.InteropServices.DllImport("kernel32.dll")]
public static extern IntPtr CreateJobObjectW(IntPtr security,IntPtr name);
[System.Runtime.InteropServices.DllImport("kernel32.dll")]
public static extern bool AssignProcessToJobObject(IntPtr job,IntPtr process);
[System.Runtime.InteropServices.DllImport("kernel32.dll")]
public static extern bool TerminateJobObject(IntPtr job,uint code);
[System.Runtime.InteropServices.DllImport("kernel32.dll")]
public static extern bool CloseHandle(IntPtr handle);'
$job = [WangPrivate.Probe]::CreateJobObjectW([IntPtr]::Zero,[IntPtr]::Zero)
if (!$job) { throw 'No private job' }
$p = $null
try {
    $p = [Diagnostics.Process]::Start($info)
    $owned = $p.Id
    $assigned = [WangPrivate.Probe]::AssignProcessToJobObject($job, $p.Handle)
    if (!$assigned -and !$p.HasExited) { throw 'Cannot own probe' }
    "Owned PID=$owned Job=$assigned"
    if (!$p.WaitForExit(10000)) { throw 'Probe timeout' }
    "PID=$owned code=$($p.ExitCode) SHA256=$((Get-FileHash -LiteralPath $exe).Hash)"
    $errlines = $p.StandardError.ReadToEnd()
    "stderr=$errlines"
    if ($p.ExitCode) { throw "Failed on fixture line $($p.ExitCode)" }
    if ($errlines -cne "") {throw "wrong diagnostic"}
} finally {
    [void][WangPrivate.Probe]::TerminateJobObject($job,1)
    if ($p -and !$p.HasExited) { $p.Kill($true); $p.WaitForExit() }
    if ($p) { $p.Dispose() }
    if (![WangPrivate.Probe]::CloseHandle($job)) { throw 'Job not closed' }
    if (Get-Process -Id $owned -ErrorAction SilentlyContinue) { throw 'PID still present' }
    $left = @(Get-CimInstance Win32_Process -Filter "Name = 'unit-timer.exe'" | Where-Object ExecutablePath -eq $exe)
    "owned_live=$($left.Count)"
    if($left.Count) { throw 'Owned process not reaped' }
}
```

## Separate integration gate

Requires the checked timer fixtures (1cf632c8), checker (345dc4ff), matching VM and regenerated runtime-fs COFF. The integration lane, not the C probe, checks both guarded Wang programs against source, cold archive and default Win64 PE, including single duration evaluation and the last discarded observer. Guarded native test filter, with the opt-in compiler and no WANG_AOT_CC:

```powershell
$env:WANG_P01_TYPED_ASYNC = '1'
cargo test -j 2 -p wang-aot --lib typed_timer::external_timer_authority_is_bound_to_the_exact_statement -- --ignored --exact
```

The private probe is not evidence of Rust compilation, public activation or cross-platform behavior.

Combined E1 integration: see [the shared Windows evidence](../check-unit-external-timer/verification.md#combined-windows-evidence-e1-only) for the exact tested tree, freestanding COFF, focused lowering check and both VM, cold-package and self-linked image controls.
