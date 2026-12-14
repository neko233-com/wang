# Private Win64 Unit pair probe

Foshan, isolated base `65c51f7e2f9b10f9ce15726c11553462c33138c5`, MSVC x64 tools 14.44.35228.0. The probe exited 0 within ten seconds, PID 67752 reaped and no owned image left alive. SHA-256 `AA777D54EA0706A569D33C46A457C251DC1969CD46E790925537BC283491321F`.

- Fifteen malformed registrations, including an unregistered second Task, mismatched edges and invalid owner shapes, left no registered waiter.
- Both PCs delivered the three distinct terminal controls. The C dispatcher refused a cycle, Start, unknown and duplicate deliveries and malformed routes. Legacy Join and signed child controls were checked separately. Twelve sentinel words survived both dispatches.
- Six live cases covered two dormant registrations, one handle in both slots, cancellation of either target, cancellation of the observer on the second target, and an invalid returned jump. Every accepted case released once and drained its tickets.

Run in a PowerShell 7 x64 MSVC developer shell:

~~~powershell
$base = [IO.Directory]::CreateDirectory((Join-Path $PWD ('build/unit-pair/' + [guid]::NewGuid().ToString('N')))).FullName
$exe = Join-Path $base 'unit-pair.exe'
cl.exe /nologo /O2 /Gy /Gw /GS- /Zl /Brepro /TC /std:c11 "/Fo$base\unit-pair.obj" "/Fe$exe" crates/wang-aot/tests/fixtures/windows_unit_pair.c /link /NODEFAULTLIB /ENTRY:mainCRTStartup /SUBSYSTEM:CONSOLE /OPT:REF kernel32.lib libvcruntime.lib libcmt.lib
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

This is runtime evidence only, not evidence that a Rust-generated thunk was executed. The two older standalone C fixtures were updated to the new control contract, not rerun here. The live Wang Arc checks belong to the coordinated compiler verification. With the shared fixtures present and the runtime object rebuilt, run under the bounded build supervisor:

~~~powershell
$env:WANG_P01_TYPED_ASYNC = '1'
cargo test -j 2 -p wang-aot --lib typed_unit:: -- --include-ignored --test-threads=1
~~~
