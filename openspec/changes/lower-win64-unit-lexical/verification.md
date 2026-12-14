# Two levels of Unit choice on Win64

Base d50d9ba1a2844d4450c5504f0d16b60c2c98741b with coordinated fixture d19c46135db64f66d72e19ff3337af8e47183b79. Private, disabled by default.

Foshan x64 MSVC 14.44.35207. One freestanding probe completed ten schedules plus sixteen malformed registrations. PID 18560 assigned to an unnamed private job, exited 0 within ten seconds. Job closed; no owned PID or matching executable remained. SHA-256 92E2BDC512194AEF1D7ACDEBC76E5D5178F9F3ACCD16CA74A89C0ED7848EEB5E.

- Owner traces 123578, 124578 and 1678 cover both inner decisions and the fallback. The latter kept the middle Task independent and blocked until cleanup. Four-Task success followed 12357. Each controlled wait held one dormant ticket, no active thread and no unselected waiter.
- The injected condition and arm faults stopped at 12 and 123 respectively. The only stderr lines were "wang: task panic: nested condition fault" then "wang: task panic: nested arm fault". Separate early cancellation cases stopped before the inner and merge deliveries.
- A cross-arm jump and a stale lexical mask stopped at 123 and 1235. No post-refusal site ran. Wrong width, scope and owner tags, masks, slot kinds, edges and mixed serial/single-Task tuples did not transfer a ticket.
- Strong count returned to one with no duplication of a release or use of the shadow integer as an owner. No remaining active worker, pending wait or allocation above the expected process-lifetime Task records.

The probe replaces generated callbacks. It exercises actual task registration, wait lists, cancellation, panic publication and reference counts, but does not prove compiler restoration of same-named bindings or the self-linked PE.

Reproduce in a new x64 developer PowerShell 7 from the checkout root:

~~~powershell
$dest = [IO.Directory]::CreateDirectory((Join-Path $PWD ('build/unit-lexical/' + [guid]::NewGuid().ToString('N')))).FullName
$exe = Join-Path $dest 'unit-lexical.exe'
cl.exe /nologo /O2 /Gy /Gw /GS- /Zl /Brepro /TC /std:c11 "/Fo$dest\unit-lexical.obj" "/Fe$exe" crates/wang-aot/tests/fixtures/windows_unit_lexical.c /link /NODEFAULTLIB /ENTRY:mainCRTStartup /SUBSYSTEM:CONSOLE /OPT:REF kernel32.lib libvcruntime.lib libcmt.lib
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
    if ($errlines -cne "wang: task panic: nested condition fault`nwang: task panic: nested arm fault`n") {throw "wrong diagnostic"}
} finally {
    [void][WangPrivate.Probe]::TerminateJobObject($job,1)
    if ($p -and !$p.HasExited) { $p.Kill($true); $p.WaitForExit() }
    if ($p) { $p.Dispose() }
    if (![WangPrivate.Probe]::CloseHandle($job)) { throw 'Job not closed' }
    if (Get-Process -Id $owned -ErrorAction SilentlyContinue) { throw 'PID still present' }
    $left = @(Get-CimInstance Win32_Process -Filter "Name = 'unit-lexical.exe'" | Where-Object ExecutablePath -eq $exe)
    "owned_live=$($left.Count)"
    if($left.Count) { throw 'Owned process not reaped' }
}
~~~

In the coordinated tree with checker, fixtures and regenerated Win64 runtime:

~~~powershell
$env:WANG_P01_TYPED_ASYNC = '1'
cargo test -j 2 -p wang-aot --lib typed_unit::lexical::checked_nested_decisions_restore_only_root_epochs -- --ignored --exact --test-threads=1
~~~

Verify source, cold archive and PE against the original nested graph oracle, including both diagnostics and the exact root values. For the gated worker release nested-release-first, outer, inner and merge at the successive original milestones. Check the PE inventory for no additional thread IDs and one fewer thread at each parked epoch. Run the disabled reader separately. None of these integrated steps is claimed by the standalone C group.
