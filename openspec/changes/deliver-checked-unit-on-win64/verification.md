# Win64 Unit scheduler evidence

Isolated base `d57e3b0248a5d5a29b82546410acbed9b3b35279`. Foshan x64 MSVC 19.44.35228.0. Run from the repository root in an x64 MSVC developer PowerShell 7.4+ session. This standalone fixture includes the production C runtime; it is not the Wang self-linked PE.

~~~powershell
$base = [IO.Directory]::CreateDirectory((Join-Path $PWD ('build/unit-outcome/' + [guid]::NewGuid().ToString('N')))).FullName
$exe = Join-Path $base 'outcome.exe'
cl.exe /nologo /O2 /Gy /Gw /GS- /Zl /Brepro /TC /std:c11 "/Fo$base\outcome.obj" "/Fe$exe" crates/wang-aot/tests/fixtures/windows_resume_outcome.c /link /NODEFAULTLIB /ENTRY:mainCRTStartup /SUBSYSTEM:CONSOLE /OPT:REF kernel32.lib libvcruntime.lib libcmt.lib
if ($LASTEXITCODE) { throw 'Cannot build scheduler probe' }
$info = [Diagnostics.ProcessStartInfo]::new($exe)
$info.UseShellExecute = $false
$info.CreateNoWindow = $true
[void]$info.Environment.Remove('WANG_AOT_MEMSTATS')
$p = [Diagnostics.Process]::Start($info)
try {
    if (!$p.WaitForExit(10000)) { throw 'Probe timeout' }
    if ($p.ExitCode) { throw "Failed on fixture line $($p.ExitCode)" }
} finally {
    if (!$p.HasExited) { $p.Kill($true); $p.WaitForExit() }
    $p.Dispose()
}
~~~

Exit 0, owned PID reaped. Probe executable SHA-256 `989f596db429a1d32c8de4bddca2336effbcdef7c41fe37bb9d74c9851291c12`.

- Three terminal causes × two registration orders × old Join and new Unit projections. Body exit with live descendant publishes nothing; failure outranks cancellation.
- A refused ancestor maps to false for old Join but cannot invoke the Unit body. Malformed selector, missing mask, mixed markers, nonterminal edge, extra capture and forged target are rejected.
- The actual dispatcher admits a held target, explicit waiter cancellation, normal completion and eight cancellation races. The dormant waiter has no thread or worker ID and the next worker counter is unchanged. Every receipt sees at most one delivery, exactly one release and no residual pending, live or dormant ticket.

Only this focused C probe ran in the native lane. The 100-race checked Wang fixture, generated Arc release and default PE require separate coordinated results. No hosted run, cross-platform gate or full suite.

## Foshan combined Phase-A receipts, local only

- Source candidate `17ea708b63625576874bf8380e0fd6b8ef5c8d8e`; regenerated MSVC runtime COFF SHA-256 `970fc23a3b388a3d90157501b26249989172ced515b8c19db656751e208262fd`. Enabled CLI SHA-256 `e84ed03a1502b25db17e86f25648f8c2373aaba362d1f3b0610ecf4ddd9809b3`.
- Enabled targeted groups: checked Unit/retained int32/archive groups passed 4, 3, and 4; scheduler/terminal group passed 5 including the guarded VM Unit scope/cancellation test. Same migrated fixture completed 100 ready-versus-cancel iterations in source VM, cold archive with loose source removed, and a fresh self-linked Win64 PE. All used its original completion/single-delivery predicates and each-iteration Arc baseline assertion.
- Two pinned historical readers rejected the actual generated archive before installation: ABI 2 at the compatibility gate, and the prior private signed-int32 ABI 3 through semantic recheck. The rebuild of this same source with the experimental capability off passed scoped checker/archive tests, rejected ABI 3 before install and ran the unchanged legacy race in VM and fresh PE.
- Time-bounded groups had no newly residual Wang processes. The C probe and VM scheduler tests cover the distinct outcomes and drain, but a distinct user-level three-way nominal observer on actual Win64 PE remains open. These are selected Windows groups, not the complete Phase A, retained fixture census, full gate, or permission to enable on main.

The named ignored regression `captured_unit_distinguishes_ready_cancelled_and_failed` passed on the integrated Windows-only candidate `a0c3038b53078d583f3b53463e6d74679d2e0f05`: 1 passed, 0 failed, 3 filtered. It executes actual Wang source VM and self-linked PE with the same three targets, checks byte-identical stdout and the single intentional panic diagnostic, and distinguishes a cancellation after the target's handshake. No additional Wang process remained. This adds the three-way observer; it does not modify runtime, checked semantics, default activation or archive compatibility.
