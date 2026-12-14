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
