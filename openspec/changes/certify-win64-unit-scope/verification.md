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
