# Focused evidence: single Unit accumulator

Foshan, detached base `6367b15f47fe2a295204fcc1851adda63942e336`, MSVC x64 14.44.35207. This lane ran one bounded **C scheduler probe**, not the compiler or emitted PE. The controlled callback stands in for checked stores; the scheduler, panic path, task registry, Arc operations, cancellation and cleanup are the real private implementations. No Cargo build, production COFF or default change.

## Results

PID 83740, private Job assignment true, exit 0 within 10 seconds, no owned PID or same-path process left. Probe SHA256 `98DBF1329F0DFCD34944D8852CC443393E2AF8DDCCAB068C83B9CF596820ECC5`. Stderr exactly `wang: task panic: division by zero\n` once, not the later secondary cause.

- Fifteen invalid starts rejected without transfer, including the reserved 10 profile, changed width, ordinary launcher metadata, missing guard, unknown bits, extra owner, absent fourth capture and a registered Task in the owner slot.
- Fourteen scheduler paths: uint8 natural 34 and early 10 after wrapping to zero, int32 convergence at 3, fault, cancellation inside PC2, malformed mask, four noncanonical signed/unsigned words, changed owner, changed Boolean, unexpected spare word and the old read-only control.
- Invalid or cancelled writable iterations restored the prior PC2 (index 1, committed 4 or 1, correct allowance and mask). The callback checked unchanged captures, a single ticket and a single release, Arc count recovery, independent last-target ownership and no leaked pending worker, waiter or frame. Registry records intentionally survive.

Reproduce in a fresh pwsh 7 MSVC x64 developer shell from the repository root:

```powershell
$dest = [IO.Directory]::CreateDirectory((Join-Path $PWD ('build/unit-writeback/' + [guid]::NewGuid().ToString('N')))).FullName
$exe = Join-Path $dest 'unit-writeback.exe'
cl.exe /nologo /O2 /Gy /Gw /GS- /Zl /Brepro /TC /std:c11 "/Fo$dest\unit-writeback.obj" "/Fe$exe" crates/wang-aot/tests/fixtures/windows_unit_writeback.c /link /NODEFAULTLIB /ENTRY:mainCRTStartup /SUBSYSTEM:CONSOLE /OPT:REF kernel32.lib libvcruntime.lib libcmt.lib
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
    if ($errlines -cne "wang: task panic: division by zero`n") {throw "wrong diagnostic"}
} finally {
    [void][WangPrivate.Probe]::TerminateJobObject($job,1)
    if ($p -and !$p.HasExited) { $p.Kill($true); $p.WaitForExit() }
    if ($p) { $p.Dispose() }
    if (![WangPrivate.Probe]::CloseHandle($job)) { throw 'Job not closed' }
    if (Get-Process -Id $owned -ErrorAction SilentlyContinue) { throw 'PID still present' }
    $left = @(Get-CimInstance Win32_Process -Filter "Name = 'unit-writeback.exe'" | Where-Object ExecutablePath -eq $exe)
    "owned_live=$($left.Count)"
    if($left.Count) { throw 'Owned process not reaped' }
}
```

## Integration remains separate

With the matching runtime object, checked proofs, VM and fixtures `82132c40177e2ba8540fddb967597f011acdc92a` integrated, run under the coordinator's bounded watchdog:

```powershell
$env:WANG_P01_TYPED_ASYNC='1'
cargo test -j 2 -p wang-aot --lib typed_unit::counted:: -- --ignored --test-threads=1
```

Verify the original counted range and the writeback profile. Compare migrated accumulator stdout and its one division trap against `resumable_task_parity.rs`; drive the loop worker through first/step/final markers as in `verify-windows-resumable-tasks.ps1` with source VM, cold archive and actual default Win64 PE. Check disabled dialect separately.
