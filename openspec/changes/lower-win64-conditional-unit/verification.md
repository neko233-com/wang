# Conditional Unit Win64 evidence

Base `2e7b513f0a4ec7bba3c51676ac74cf89537ecbd5`; matching source fixtures `74654c46e2c24caf561d4c5693f9d01d90cdc8a5`. Isolated, disabled by default, Foshan Windows x64, MSVC 14.44.

One freestanding native probe, 10 schedules plus 12 malformed registrations. PID 104524 exited 0 within 10 seconds with empty stderr; verified no live owned PID or matching executable. SHA-256 `E34E2412A1253196315CC27C05B3FCDB967309436ACC55AF5FD8C00C665ABF81`.

- Both fourth-slot forms followed only PC1/2/4 or PC1/3/4. Only the selected target had a waiter; its linked ticket had no active thread. The other target remained unsignalled until explicit cleanup.
- Both forms accepted cancellation while parked on the selected arm. Bad 1-to-4 and 2-to-3 actions, a bad root spill epoch, and a failed predicate each stopped before any unauthorized delivery. Each registration released once. Real synchronized Arc counts returned to one; the fourth Task was never reinterpreted as a retained owner.
- Malformed width, owner marker, scoped flag, targets, edges, null capture and a registered Task substituted for an Arc were refused before ownership transfer. The real Task registry is checked under the heap gate; the extra negative lookup is linear in that registry only on the four-site Arc route. Positive Arc typing belongs to the compiler, not an arbitrary pointer probe.
- No dormant tickets, pending workers or extra allocations beyond process-lifetime Task records remained.

**Boundary:** the callbacks stand in for generated code and use actual scheduler, gate and ownership operations. This checks the selected target and live worker ticket, not the generated predicate, actual PE thread inventory or Wang panic output.

Reproduce from the checkout root in a VS x64 developer PowerShell 7 session:

~~~powershell
$dest = [IO.Directory]::CreateDirectory((Join-Path $PWD ('build/unit-select/' + [guid]::NewGuid().ToString('N')))).FullName
$exe = Join-Path $dest 'unit-select.exe'
cl.exe /nologo /O2 /Gy /Gw /GS- /Zl /Brepro /TC /std:c11 "/Fo$dest\unit-select.obj" "/Fe$exe" crates/wang-aot/tests/fixtures/windows_unit_select.c /link /NODEFAULTLIB /ENTRY:mainCRTStartup /SUBSYSTEM:CONSOLE /OPT:REF kernel32.lib libvcruntime.lib libcmt.lib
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
    $left = @(Get-CimInstance Win32_Process -Filter "Name = 'unit-select.exe'" | Where-Object ExecutablePath -eq $exe)
    "owned_live=$($left.Count)"
    if($left.Count) { throw 'Owned process not reaped' }
}
~~~

In the coordinated tree with checker, source fixtures and rebuilt runtime object:

~~~powershell
$env:WANG_P01_TYPED_ASYNC = '1'
cargo test -j 2 -p wang-aot --lib typed_unit::unit_select_rejects_wrong_orientation_masks_and_worker -- --ignored --exact --test-threads=1
~~~

The driver fixture must evaluate its predicate four times, converge only twice, print `branch ownership clean` and emit exactly the two expected task panics (`arm fault`, then `condition fault`). For the worker fixture use separate working directories for both choices and the existing `branch-release-first`, `branch-release-selected`, `branch-release-final` markers; only the false run sets `branch-take-false`. Check stdout in order and confirm the PE thread inventory declines by one per dormant stage with no new IDs. Compiler, source, cold archive, PE and disabled controls remain coordinated verification, not claimed here.
