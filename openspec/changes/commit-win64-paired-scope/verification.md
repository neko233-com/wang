# Win64 ordered scope proof

Isolated base `d47ba106ef334f8cc3bcceef821ce87cf3a79897`, matching checked input/IR `90d892bf5239bdcc4de556ba4ba183a516262448`. Foshan Windows x64, MSVC 14.44.35228.0.

One bounded freestanding probe, 12 cases. The first run (PID 84540, reaped) emitted six nested panics because an ordinary empty closed receive had been interpreted as completion. That was not valid evidence of abort parity. After restricting the worker epilogue to the exact paired target and sibling and verifying their own gate, the same 12 cases exited 0 inside 10 seconds. Only the two healthy cases produced the nested panic, exactly once each. All ten abort paths produced none. PID 131600 reaped, owned processes left 0. Probe SHA-256 `2ECF942484C8CC90F4A51EE81929B4909A3F213106031A85ED98387514622B7C`.

The probe uses real scheduling, registration, cancellation, channels, failure aggregation and drain. Cases cover a consumed first item, two buffered items, failed parent TLS, omitted first registration or Send, omitted second dispatch, rejected sibling thread, missing second Send, failed branch/sibling TLS and 256/255 prior dormant tickets. Rejected work returned no fabricated observer. Previously committed observations survived a second rejection. After normal branch failure the scope was not terminal until a non-cancelled sibling was released. Abort checks distinguish Failed from Cancelled. There were no pending or dormant tickets or leaked non-registry allocations.

**Boundary:** The callbacks and the root's first-error recording and gate closure are C stand-ins. This does not prove the generated driver. Two OS hooks inject only TLS and dispatch failures.

Reproduce from the checkout root in a VS x64 developer PowerShell 7 session:

~~~powershell
$dest = [IO.Directory]::CreateDirectory((Join-Path $PWD ('build/unit-failure/' + [guid]::NewGuid().ToString('N')))).FullName
$exe = Join-Path $dest 'unit-failure.exe'
cl.exe /nologo /O2 /Gy /Gw /GS- /Zl /Brepro /TC /std:c11 "/Fo$dest\unit-failure.obj" "/Fe$exe" crates/wang-aot/tests/fixtures/windows_unit_failure.c /link /NODEFAULTLIB /ENTRY:mainCRTStartup /SUBSYSTEM:CONSOLE /OPT:REF kernel32.lib libvcruntime.lib libcmt.lib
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
    $left = @(Get-CimInstance Win32_Process -Filter "Name = 'unit-failure.exe'" | Where-Object ExecutablePath -eq $exe)
    "owned_live=$($left.Count)"
    if($left.Count) { throw 'Owned process not reaped' }
}
~~~

In a separate coordinated tree with the matching checker, fixture and freshly embedded object:

~~~powershell
$env:WANG_P01_TYPED_ASYNC = '1'
cargo test -j 2 -p wang-aot --lib typed_failure::unit_failure_private_entries_and_ordered_observers -- --ignored --exact --test-threads=1
~~~

Source VM, cold archive and actual default self-linked PE must each produce one `failure propagated without cancelling sibling` and one task panic `nested-resumable-fault`. Earlier handoff/drain and disabled-reader controls are integration gates, not inferred from a C probe.

## Integrated C2c receipt (Windows on Foshan)

- Exact code tested 907c7c393de0b59eea0a74b0573e17d71b104e2e, regenerated COFF 2E4F1F7623F867A8C9137A645C42B6797E79AC015DD7EE9F368A3642D33C8845, experimental CLI 4338E35C288A00B7BE6DA556B6DCCA539E399D8788C6657A25E68AB0588DBC58, flag-off CLI A143FC3A6BBB8B15103D400A68159F9BDC8E1864802098F6A00A323D9A31C32D (SHA-256). 41 exact core focused tests passed (4 child, 22 source, 11 archive, 2 proof mutation, 4 scoped scheduler); no core sources changed during the later AOT test-only borrow repair. One actual focused native lowering test then passed.
- C-only one affected rerun passed all 12, preserving the first committed observation under second failure; exactly two intentional leaf panics in the two healthy cases, zero in the 10 abort paths. VM scoped tests likewise verify partial commit and a valid Failed observer. The native C root cleanup is modeled, not a generated PE fault injection.
- Actual healthy scenario (expected nested task failure plus healthy sibling) produced exactly one stderr "wang: task panic: nested-resumable-fault" and stdout "failure propagated without cancelling sibling" independently in source VM, source-removed cold package, and the real self-linked Windows PE. The nested Ready drain control still passed source VM and PE. Own processes all terminated; no newly observed Wang leftovers.
- Same-source flag-off 22 + 11 focused checks and original whole legacy scope source VM and PE passed. The ABI2 reader rejected the true experimental package before parsing, and C2b ABI3 on checked source reproof before any install. The original ancestor subsection has not been converted; no full original scope migration, defaults, main, new public ABI or cross-platform gate is claimed.
