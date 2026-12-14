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

The C probe is not evidence for the 100-race checked Wang fixture or generated Arc release. Those results belong to coordinated integration.

## Nominal Unit terminal parity

On isolated combined revision `17ea708b63625576874bf8380e0fd6b8ef5c8d8e`, the native lane ran the enabled CLI (SHA-256 `E84ED03A1502B25DB17E86F25648F8C2373AABA362D1F3B0610ECF4DDD9809B3`) on `crates/wang-cli/tests/support/typed_unit_outcomes.wang.txt` as a fresh `entry.wang`. Both `wang run entry.wang` and the image from `wang build entry.wang --no-plugins -o native` exited 0. The pack identified `bin-aot` with a PE runtime, no hosted override. Both executions emitted exactly `1\n2\n3\n` on stdout and `wang: task panic: unit-target-failure\n` on stderr. Owned PIDs 127884 (VM), 124608 (build) and 43440 (PE) were all reaped (20/30/20 second limits); zero processes from the private image directory remained. The generated PE had SHA-256 `6151ABEEF944B4D9F9988DCEECF460490AC1B605089B5E474EEE4E99F9A1EF59`.

The completed and failed targets are joined before registration. For cancellation, the target signals readiness and stays behind a closed gate; the registered observer is still pending when the target is cancelled. Every observer succeeds independently, and a two-slot channel makes a duplicate delivery visible before the next observer starts. No mock status or sleep is involved.

The opt-in Rust regression uses the same source, pack checks, byte comparisons and existing process-tree watchdog. To repeat on the coordinated Windows build with its rebuilt runtime object, run the following focused group under a bounded build supervisor:

~~~powershell
$env:WANG_P01_TYPED_ASYNC = '1'
cargo test -j 2 -p wang-cli --test typed_child_win64 -- --ignored --exact captured_unit_distinguishes_ready_cancelled_and_failed
~~~

The evidence above is from the sealed CLI and its generated image, not a second Cargo invocation, cold archive, hosted execution or cross-platform gate.
