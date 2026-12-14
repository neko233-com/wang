# Windows x64 focused verification

Base: `df428513d6c56d0b83bae929706bc1d754c89a3f` on Foshan. This checks the existing checked Join path only; no generalized typed payload, cross-platform validation or full suite.

## Private cause and consumption

Run from the repository root in an x64 MSVC developer PowerShell 7.4+ session. Only this standalone white-box fixture uses the MSVC linker and static compiler support libraries. It includes the production freestanding runtime; no probe is linked into the default Wang PE.

~~~powershell
$base = [IO.Directory]::CreateDirectory((Join-Path $PWD ('build/resume-outcome/' + [guid]::NewGuid().ToString('N')))).FullName
$exe = Join-Path $base 'outcome.exe'
cl.exe /nologo /O2 /Gy /Gw /GS- /Zl /Brepro /TC /std:c11 "/Fo$base\outcome.obj" "/Fe$exe" crates/wang-aot/tests/fixtures/windows_resume_outcome.c /link /NODEFAULTLIB /ENTRY:mainCRTStartup /SUBSYSTEM:CONSOLE /OPT:REF kernel32.lib libvcruntime.lib libcmt.lib
if ($LASTEXITCODE) { throw 'Cannot build scheduler probe' }
$info = [Diagnostics.ProcessStartInfo]::new($exe)
$info.UseShellExecute = $false
$info.CreateNoWindow = $true
[void]$info.Environment.Remove('WANG_AOT_MEMSTATS')
$p = [Diagnostics.Process]::Start($info)
try {
    if (!$p.WaitForExit(5000)) { throw 'Probe timeout' }
    if ($p.ExitCode) { throw "Failed on fixture line $($p.ExitCode)" }
} finally {
    if (!$p.HasExited) { $p.Kill($true); $p.WaitForExit() }
    $p.Dispose()
}
~~~

Exit 0. The probe checks Completed, Cancelled and Failed both before and after registration, body return with a live child, simultaneous cancellation and failure, the actual ready link and cause, callback value/count, refusal of duplicate delivery, a refused ancestor cycle, waiter cancellation without a target result and the PC 0 prologue boundary.

## Source and self-linked PE

In the same shell with no hosted override, rebuild only the Windows runtime and CLI. An existing warm Cargo target may be used.

~~~powershell
pwsh -NoProfile -File scripts/build-aot-runtime.ps1 -Force
cargo build --offline --locked -j 2 -p wang-cli --bin wang
$target = if ($env:CARGO_TARGET_DIR) { $env:CARGO_TARGET_DIR } else { 'target' }
$wang = Join-Path $target 'debug/wang.exe'
./scripts/verify-windows-resumable-tasks.ps1 -Wang $wang -Modes VM,PE -Fixtures join,workers,two_joins,scope,scope_race -Rounds 1
~~~

Built on Foshan using Visual Studio 2022 MSVC x64. The checked-in object was rebuilt from `runtime.c` and the merged stack probe. SHA-256: `01e405d60a743a35592b18e0bc606db7ff21fb8621977d1f4899102450b3885a` (145103 bytes). No other generated objects are part of this change.

Both modes passed these five fixtures, including exact output and diagnostics, capture release, repeated registration, ancestor Join refusal, child drain, and 100 scoped cancellation races per mode. At 128 parked frames, the actual OS thread IDs were unchanged (source VM 20 → 20; default PE 2 → 2). These are sample observations, not worker limits or proof for other targets.

In addition, run `crates/wang-cli/tests/support/resumable_local_deadline.wang` through `wang run` and `wang build <source> --no-plugins -o <fresh-directory>`, check `wang.pack.json` for `bin-aot` and `retention.pe_runtime`, then run the produced PE. Both exited 0 with empty stderr and exactly:

~~~text
wave prologue
frame activated
wave prologue
cooldown expired
wave prologue
invalid cooldown stayed failed
~~~

The selected parity script had an outer 150-second watchdog in addition to its own per-process deadlines. The extra deadline example used 25 seconds for each run, 45 for compilation. Cleanup was restricted to owned process handles with a final check of both isolated worktree paths: zero live processes.
