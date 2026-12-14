# Win64 scoped ancestor evidence

Isolated base `55fd7bc83d4b516058895303cc86211c9278e67c`; fixture `df06d4b14e6f235480659a21d2cf3f9cf914e9c3` and matching checker API `95842cee2d0facbf488b6ca818310c1fe2e611d1`. Foshan Windows x64, MSVC 14.44, private compile guard only.

One freestanding C probe ran seven cases under a 10-second deadline. PID 63892 exited 0, empty stderr, verified PID and exact-path survivors 0. SHA-256 `9564E419407CA08B2AA9FBB0ADAEB07ECFCC38D58FB3DF285F89319C2A8A53CD`.

- An authenticated self handoff accepted exactly the real callback Task, rejected replay and invalid slot/role/channel combinations, observed Ready on the independent first Task and returned false from the explicit parent Join. The observer had no nested launch permit.
- Aborting the private self handoff or leaving before observer registration woke the private reader; neither fabricated a child nor cancelled the external Task.
- First-site and second-site Unit ancestor cycles created zero and one resume worker, respectively. Only the legal first site ran in the latter case. Each refused child failed without cancellation. A prior cancellation remained cancellation. A legacy status waiter still observed false.
- All registered frames released exactly once. Probe-local per-thread critical-section depth was zero in every release. No pending workers, dormant tickets, residual child links or live non-registry allocations remained beyond the baseline. Process-lifetime task records are counted separately.

**Boundary:** the probe runs actual scheduler and channel functions; its callbacks and driver stand in for generated code. It does not replace compiler, source, archive or actual PE evidence.

Reproduce from the checkout root in a VS x64 developer PowerShell 7 session:

~~~powershell
$dest = [IO.Directory]::CreateDirectory((Join-Path $PWD ('build/unit-ancestor/' + [guid]::NewGuid().ToString('N')))).FullName
$exe = Join-Path $dest 'unit-ancestor.exe'
cl.exe /nologo /O2 /Gy /Gw /GS- /Zl /Brepro /TC /std:c11 "/Fo$dest\unit-ancestor.obj" "/Fe$exe" crates/wang-aot/tests/fixtures/windows_unit_ancestor.c /link /NODEFAULTLIB /ENTRY:mainCRTStartup /SUBSYSTEM:CONSOLE /OPT:REF kernel32.lib libvcruntime.lib libcmt.lib
if ($LASTEXITCODE) { throw 'Probe build failed' }
$info = [Diagnostics.ProcessStartInfo]::new($exe)
$info.UseShellExecute = $false
$info.CreateNoWindow = $true
$info.RedirectStandardError = $true
[void]$info.Environment.Remove('WANG_AOT_MEMSTATS')
$p = [Diagnostics.Process]::Start($info)
$owned = $p.Id
try {
    if (!$p.WaitForExit(10000)) { throw 'Probe timeout' }
    "PID=$owned code=$($p.ExitCode) SHA256=$((Get-FileHash -LiteralPath $exe).Hash)"
    $errlines = $p.StandardError.ReadToEnd()
    "stderr=$errlines"
    if ($p.ExitCode) { throw "Failed on fixture line $($p.ExitCode)" }
} finally {
    if (!$p.HasExited) { $p.Kill($true); $p.WaitForExit() }
    $p.Dispose()
    if (Get-Process -Id $owned -ErrorAction SilentlyContinue) { throw 'PID still present' }
    $left = @(Get-CimInstance Win32_Process -Filter "Name = 'unit-ancestor.exe'" | Where-Object ExecutablePath -eq $exe)
    "owned_live=$($left.Count)"
    if($left.Count) { throw 'Owned process not reaped' }
}
~~~

In a separate coordinated tree with checker, fixture and rebuilt embedded object:

~~~powershell
$env:WANG_P01_TYPED_ASYNC = '1'
cargo test -j 2 -p wang-aot --lib typed_ancestor::unit_ancestor_capture_is_not_an_await_or_launch_edge -- --ignored --exact --test-threads=1
~~~

The positive source VM, cold archive and default self-linked PE must each print `ancestor join delivered false` once. A second Unit await on the proven ancestor must fail static checking, not become a fourth terminal case. The coordinated build also owns disabled and existing scope controls.
