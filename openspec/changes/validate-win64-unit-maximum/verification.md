# Win64 Unit sequence-limit evidence

Foshan x64 MSVC tools 14.44.35228.0, isolated base `410c7a6349463660a949ce0cb3eb1e322d0eacba`. Bounded probe exit 0; PID 83740 reaped, no remaining fixture images. SHA-256 `5BFA12604651B5F0C336222942550979E7560089D5C5832966B75A3307F8032F`.

The freestanding runtime rejected 20 malformed registration attempts before ownership transfer. The six live cases used a ready target, an initially parked observer, target cancellation, observer cancellation, an illegal PC7 to PC9 transfer, and a follow-up observation of that actual failed task. The probe detected any alteration of the twelve spill sentinels across epochs `0,7,31,127,511,1023,2047,4095,4095`. It observed no worker allocation while dormant, exactly one release per admitted frame and no pending or parked ticket after drain.

Run from the repository root in an x64 MSVC developer PowerShell 7 session:

~~~powershell
$base = [IO.Directory]::CreateDirectory((Join-Path $PWD ('build/unit-maximum/' + [guid]::NewGuid().ToString('N')))).FullName
$exe = Join-Path $base 'unit-maximum.exe'
cl.exe /nologo /O2 /Gy /Gw /GS- /Zl /Brepro /TC /std:c11 "/Fo$base\unit-maximum.obj" "/Fe$exe" crates/wang-aot/tests/fixtures/windows_unit_maximum.c /link /NODEFAULTLIB /ENTRY:mainCRTStartup /SUBSYSTEM:CONSOLE /OPT:REF kernel32.lib libvcruntime.lib libcmt.lib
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

The callback is a probe, not generated code. Rebuild the embedded object and use the coordinated fixture under a bounded supervisor for the separate compiler gate:

~~~powershell
$env:WANG_P01_TYPED_ASYNC = '1'
cargo test -j 2 -p wang-aot --lib typed_unit::unit_maximum_ -- --ignored --test-threads=1
~~~

The actual `typed_unit_sequence_limit.wang.txt` program must print 0 through 6 and then 39, one line each. Do not infer those results from the C probe.

## Foshan integrated B3 receipt

- Exact tested SHA dae2f941528422f25933978fbb05dcd981c1a93b; isolated Win64 COFF SHA-256 3D659B4FF6C509DB051F47E527F1BB7932D9C7B9AEB3E9DB726EDE64FB9A2F11; enabled CLI B7CA47AD6CE145F5C2D797450F5EE3D5AC983DF0AB2F835A5A0E5BA391577DD5; flag-off CLI F40DBA995867ADA6EBD24A5E987B7ABCC84976C1434655218C4D57ED90D40C0F.
- Focused Rust: 4 child, 13 source Unit, 7 archive, 1 capacity corruption group, 9 scheduler, and 6 native descriptor tests, 40 total. The VM held the ready ticket through all eight epochs, checked all 12 live scalar slots, refused earlier ticket replay and an invalid ninth site, and let the existing root drain reap the observer. The bounded independent MSVC probe checked 20 bad admissions and the distinct ready/cancelled/failed and parked-cancel paths before integration.
- The migrated source ran in VM, its own ABI3 archive ran without loose source, and the real self-linked Win64 PE ran: exact stdout 0, 1, 2, 3, 4, 5, 6, 39 (one per line); stderr empty apart from the exact ordinary archive installation notice. A previous three-site control also passed VM and PE. No owned Wang leftovers.
- Same-source flag-off 4 + 13 + 7 Rust checks passed; original sequence limit still passes VM and Win64 PE. ABI2 rejects the archive before parse/install. B2 ABI3 independently rechecks the source and rejects the unsupported >3 route before install. No change in default, production public ABI, cross-platform gates or main; migration count is 10 of 29 in these laboratory sources.
