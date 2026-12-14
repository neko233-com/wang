# Win64 capture admission evidence

Base `ff297f89890fd13a3b2850c7accb35a171e8959f`. On Foshan, x64 MSVC tools 14.44.35228.0, the C-only fixture exited 0 within 10 seconds. PID 70256 was reaped with no surviving image in its private directory. Probe SHA-256: `A679039F9651F5EDE59BAB96D794189C8EB754033E53DE0EA6ACACA704D897C3`.

Eighteen malformed calls leave the registry, next worker ID and callback counts unchanged. Six valid Unit registrations cover two to four arguments, slot-2 owners at both eligible widths, valid zero scalars and a nonzero final scalar. A seventh registration checks ordinary Boolean Join. The callbacks receive the original words, run once, release once and leave no live, dormant or pending resumptions. The opaque receipt addresses are not simulated Wang Arc operations.

Reproduce in an x64 MSVC developer PowerShell 7 session:

~~~powershell
$base = [IO.Directory]::CreateDirectory((Join-Path $PWD ('build/unit-captures/' + [guid]::NewGuid().ToString('N')))).FullName
$exe = Join-Path $base 'unit-captures.exe'
cl.exe /nologo /O2 /Gy /Gw /GS- /Zl /Brepro /TC /std:c11 "/Fo$base\unit-captures.obj" "/Fe$exe" crates/wang-aot/tests/fixtures/windows_unit_captures.c /link /NODEFAULTLIB /ENTRY:mainCRTStartup /SUBSYSTEM:CONSOLE /OPT:REF kernel32.lib libvcruntime.lib libcmt.lib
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

Separate Rust gate after the coordinated runtime rebuild, under a bounded build supervisor:

~~~powershell
cargo test -j 2 -p wang-aot --lib -- --exact typed_unit::tests::private_unit_capture_marker_encodes_only_the_proved_width_and_owner
~~~

No Rust, source VM, generated PE, archive, cross-platform or full-suite result is inferred from this C-only probe.
