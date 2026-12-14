# Focused evidence: bounded Unit range

Foshan, detached base `08e01435610077f407afef68a2d496c743f0fca5`. This is **C scheduler evidence only**. The probe uses the real private freestanding scheduler and Arc operations with a controlled callback rather than generated code. No shared runtime object, Cargo build, cross-target test, or default change was made in this lane.

## One private probe

MSVC x64 14.44.35207. PID 82020 assigned to private Job, exit 0 within 10 seconds, owned PID and executable-path process count 0 after cleanup. Probe SHA256 `26FCD2683A6D5E389FE7E65A3A02C0C4C9779DE7253E55CD11467819830A5327`; only stderr `wang: task panic: counted iteration fault\n`.

- Fifteen registrations refused before transfer: guard on ordinary or unrelated Unit, invalid bounds, edge/site mismatch, reserved/role bits, bad selector, alternate, missing Arc and registered Task masquerading as Arc.
- Fifteen scheduler paths: 1/8 natural completion, guarded early and exhausted 4, target versus waiter cancellation, first iteration-helper fault, unproved or malformed break, stale or overflowed induction, out-of-scope mask, empty repeat budget, changed target and forbidden root write.
- Assertions cover the same ticket, exact worker-count deltas, one step target reused, zero workers while the observer is parked, owner count, unarmed final target on failure, no leaked waiter, one release, pending balance and retained Task registry record. Ordinary gated workers exist until their own events are released.

Reproduce in a fresh pwsh 7 MSVC x64 developer shell from the repository root:

```powershell
$dest = [IO.Directory]::CreateDirectory((Join-Path $PWD ('build/unit-counted/' + [guid]::NewGuid().ToString('N')))).FullName
$exe = Join-Path $dest 'unit-counted.exe'
cl.exe /nologo /O2 /Gy /Gw /GS- /Zl /Brepro /TC /std:c11 "/Fo$dest\unit-counted.obj" "/Fe$exe" crates/wang-aot/tests/fixtures/windows_unit_counted.c /link /NODEFAULTLIB /ENTRY:mainCRTStartup /SUBSYSTEM:CONSOLE /OPT:REF kernel32.lib libvcruntime.lib libcmt.lib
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
    if ($errlines -cne "wang: task panic: counted iteration fault`n") {throw "wrong diagnostic"}
} finally {
    [void][WangPrivate.Probe]::TerminateJobObject($job,1)
    if ($p -and !$p.HasExited) { $p.Kill($true); $p.WaitForExit() }
    if ($p) { $p.Dispose() }
    if (![WangPrivate.Probe]::CloseHandle($job)) { throw 'Job not closed' }
    if (Get-Process -Id $owned -ErrorAction SilentlyContinue) { throw 'PID still present' }
    $left = @(Get-CimInstance Win32_Process -Filter "Name = 'unit-counted.exe'" | Where-Object ExecutablePath -eq $exe)
    "owned_live=$($left.Count)"
    if($left.Count) { throw 'Owned process not reaped' }
}
```

## Joint verification pending

With checker fixtures `359c02e854b3e1b5e501b34353363656e565b86f`, checked range planner, VM and matching runtime object integrated, run through the coordinating lane's bounded process watchdog:

```powershell
$env:WANG_P01_TYPED_ASYNC='1'
cargo test -j 2 -p wang-aot --lib typed_unit::counted::checked_range_guards_have_independent_native_permission -- --ignored --exact --test-threads=1
```

Compare source VM, cold archive and real default Win64 PE stdout and exact single helper panic per migrated fixture against `resumable_task_parity.rs`. Verify the disabled dialect independently. Do not infer that result from this probe.
