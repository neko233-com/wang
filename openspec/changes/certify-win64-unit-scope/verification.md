# Win64 scoped handoff probe

Foshan x64 MSVC 14.44.35228.0, isolated base `48e72133846579dd637a6a89f5e8635cc976356b`. Exit 0 within 10 seconds, PID 74240 reaped, no residual probe process. SHA-256 `3A6AA92FC582A1538DB58CA2E18FE71EDAB8AF9AF440F87DF5B486EB3EE414C5`.

The fixture substituted the parent and child callbacks and intercepted only OS thread creation and TLS installation to force failure. The live registry, channel and scheduler refused root, detached and ordinary parents, invalid mappings, wrong captures, duplicate registration and incorrect or repeated publication. The ordinary scoped token and non-private channel retained their behavior. The six live cases covered successful completion, parent cancellation with permuted slots, TLS failure, early exit before and after child binding, and 256 real dormant waiters saturating capacity. The latter still delivered a valid Failed handle. The probe checked scoped context and frame allocation deltas, parent/child and waiter links, worker IDs, exactly one release per admitted child and no residual pending or dormant ticket. Ordinary registry records still live for the process.

Run from the repository root in an x64 MSVC developer PowerShell 7 session:

~~~powershell
$base = [IO.Directory]::CreateDirectory((Join-Path $PWD ('build/unit-scope/' + [guid]::NewGuid().ToString('N')))).FullName
$exe = Join-Path $base 'unit-scope.exe'
cl.exe /nologo /O2 /Gy /Gw /GS- /Zl /Brepro /TC /std:c11 "/Fo$base\unit-scope.obj" "/Fe$exe" crates/wang-aot/tests/fixtures/windows_unit_scope.c /link /NODEFAULTLIB /ENTRY:mainCRTStartup /SUBSYSTEM:CONSOLE /OPT:REF kernel32.lib libvcruntime.lib libcmt.lib
if ($LASTEXITCODE) { throw 'Probe build failed' }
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

Separate gated compiler test after integrated COFF rebuilding, using the bounded Windows supervisor:

~~~powershell
$env:WANG_P01_TYPED_ASYNC = '1'
cargo test -j 2 -p wang-aot --lib typed_scope::unit_scope_ -- --ignored --test-threads=1
~~~

## Foshan integrated C1 receipt

- Exact tested SHA f8fa58991533afc13b5178752d9d07b2d2ec6706. Isolated Win64 COFF SHA-256 571C43E9E9FEC0343945148B59369B53271C2C2F754C4D006B84DFD651BDE8C5; enabled CLI F1AFC5332CA611F8FA645101E3A3026D9BE0A72FC39BD30AC398B40AD869F104; flag-off CLI BCFE16A28DCF0E1F1342CF1C3A894507F0BDE5A1EEEF49CFEACCB9ECEB0CEC6D.
- Scoped local groups passed: 4 child, 15 source Unit, 8 archive, 1 corrupt scoped proof, 10 scheduler, and 1 Win64 Rust lowering test (39). The separate bounded MSVC probe exercised wrong owner/roles/duplicate, injected parent dispatch/TLS failures, not-published handoff, cancellation, and 256 actual suspended tickets while the failed child was still observed exactly once. VM provided the parent-submit and child-capacity checks with independent finite upstream.
- Exact source VM, recomputed cold ABI3 archive with loose source absent and real self-linked Windows x64 PE independently printed '100 scoped cancellation races' and no diagnostics beyond the usual exact cold installation notice. The previous B3 sequence ran in VM and PE. No newly residual Wang processes.
- Same-source flag-off passed the focused 4 + 15 + 8 checks and original scope race in VM and PE. Production ABI2 refused the actual ABI3 package before parse; previous B3 ABI3 refused it on checked source reproof before installation. No default or public ABI change.
- This proves only the certified private handoff. Recoverable top-level VM failure can still block on a separate owned task whose gate appears only after the failed entry, and needs root ownership/quiescence work. Finite-upstream controls and test deadlines do not prove that production path. No production readiness, whole Windows gate, cross-platform or push; laboratory count 11/29.
