# Win64 consecutive Unit decisions

Base 92acaf81869809e0ea7eaa6b1473d01c9b61fa81, matching source fixture commit 75c348767a4cce8bb211d1c9db46b622d8652585. Private guarded implementation only, disabled by default.

Foshan x64 MSVC 14.44.35207, one freestanding C probe, 13 schedules plus 12 malformed registrations. PID 116976 assigned to an unnamed private job, exited 0 within ten seconds, job closed and no owned PID or image remaining. SHA-256 FDBDD7D0DF96A5F301067DE9F459A5AFD7E21C6EF5946BDD51BD9B102BB07EC3. Stderr exactly one line: "wang: task panic: second predicate fault".

- Per graph: both initial choices followed by the opposite second arm, both directions cancelled at the second wait, one illicit PC4 jump and one invalid PC4 spill epoch. Only the selected Task had a waiter, that one dormant frame held no thread, and controlled worker counts were six for the owner graph, five for the four-Task graph, three before cancellation or rejection.
- The owner graph also reported a second-predicate panic after a temporary clone. Release saw only the prior mask 7. Successful owner steps advanced to 63 then 127, with final strong count one and exactly one release per frame. No outstanding pending worker, waiter or extra allocation beyond Task records.
- The single-slot eight-site protocol retained its own route check and rejected graph substitutions. Wrong width, owner bits, edge, count, slot and scope controls were refused before transfer.

The callbacks stand in for generated code. The probe checks the actual scheduler, Arc operations, panic latch and delivery, not the generated predicate, Wang helper cleanup or the OS thread count of a self-linked PE.

Reproduce in a new x64 developer PowerShell 7 from the checkout root:

~~~powershell
$dest = [IO.Directory]::CreateDirectory((Join-Path $PWD ('build/unit-graph/' + [guid]::NewGuid().ToString('N')))).FullName
$exe = Join-Path $dest 'unit-graph.exe'
cl.exe /nologo /O2 /Gy /Gw /GS- /Zl /Brepro /TC /std:c11 "/Fo$dest\unit-graph.obj" "/Fe$exe" crates/wang-aot/tests/fixtures/windows_unit_graph.c /link /NODEFAULTLIB /ENTRY:mainCRTStartup /SUBSYSTEM:CONSOLE /OPT:REF kernel32.lib libvcruntime.lib libcmt.lib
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
    if ($errlines -cne "wang: task panic: second predicate fault`n") {throw "wrong diagnostic"}
} finally {
    [void][WangPrivate.Probe]::TerminateJobObject($job,1)
    if ($p -and !$p.HasExited) { $p.Kill($true); $p.WaitForExit() }
    if ($p) { $p.Dispose() }
    if (![WangPrivate.Probe]::CloseHandle($job)) { throw 'Job not closed' }
    if (Get-Process -Id $owned -ErrorAction SilentlyContinue) { throw 'PID still present' }
    $left = @(Get-CimInstance Win32_Process -Filter "Name = 'unit-graph.exe'" | Where-Object ExecutablePath -eq $exe)
    "owned_live=$($left.Count)"
    if($left.Count) { throw 'Owned process not reaped' }
}
~~~

In the coordinated tree with checker, fixtures and regenerated Win64 runtime only:

~~~powershell
$env:WANG_P01_TYPED_ASYNC = '1'
cargo test -j 2 -p wang-aot --lib typed_unit::graph::ordered_decisions_guard_second_branch_and_owner_epochs -- --ignored --exact --test-threads=1
~~~

Owner stdout must preserve 10,11,20,22,82 then 10,12,20,21,128 then 10,11,20 and "multi-branch graph clean", with the one expected panic. For workers, use isolated directories and both directions (graph-right-first only for the second run). Release graph-release-first, graph-release-chosen, graph-release-other and graph-release-final at the original milestones. Expect no extra OS workers while parked. Source, cold archive, generated executable and disabled controls remain separate integration evidence.
