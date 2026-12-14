# Win64 Unit chain evidence

Foshan x64 MSVC tools 14.44.35228.0, local base `f8b10b0cfc3c850dd236b488bb3bb1a69142e357`. Probe exit 0 within 10 seconds; PID 34956 reaped, no remaining fixture image. SHA-256 `A4C7F8BAD28DF74CD6C1E1929C6536C61129E78616CA448891211FF021268F44`.

The freestanding runtime refused 14 invalid registrations, including a forged third handle, malformed selector, mismatched edge and site count, missing owner or channel, and noncanonical Boolean. A dependency cycle and a repeated invocation at PC3 did not enter the body. The live cases used three identical handles, revisited a completed first target after a cancelled second target with both valid Boolean words, cancelled the third target, and cancelled the observer at each PC. A parked observer had no thread and consumed no new worker ID. Dispatch kept all 12 sentinel words, released each frame once, and left no pending or dormant ticket.

Run from the repository root in an x64 MSVC developer PowerShell 7 session:

~~~powershell
$base = [IO.Directory]::CreateDirectory((Join-Path $PWD ('build/unit-chain/' + [guid]::NewGuid().ToString('N')))).FullName
$exe = Join-Path $base 'unit-chain.exe'
cl.exe /nologo /O2 /Gy /Gw /GS- /Zl /Brepro /TC /std:c11 "/Fo$base\unit-chain.obj" "/Fe$exe" crates/wang-aot/tests/fixtures/windows_unit_chain.c /link /NODEFAULTLIB /ENTRY:mainCRTStartup /SUBSYSTEM:CONSOLE /OPT:REF kernel32.lib libvcruntime.lib libcmt.lib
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

The receipt is an opaque test address, not a Wang Arc. For the distinct compiler gates, use the coordinated build under a bounded supervisor after the COFF rebuild:

~~~powershell
$env:WANG_P01_TYPED_ASYNC = '1'
cargo test -j 2 -p wang-aot --lib typed_unit::unit_chain_ -- --ignored --test-threads=1
~~~
