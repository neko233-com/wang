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
