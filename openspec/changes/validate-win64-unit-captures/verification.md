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

## Foshan Windows x64 combined group-A proof (isolated capability only)

- Tested code `772d513b811ddff0c2a8c02925a2033d13a2f85b`; rebuilt MSVC runtime COFF SHA-256 `b71362fa50da97358491cd9c91a20c22fb6cdb4c63e2d64d75aa2dacbd46e942`; enabled CLI SHA-256 `8ff8240a5f4e762c3c00d375cd9eca3f5160af05c779f5eb87bca4d45394a86f`.
- Enabled: checker and retained i32/archive groups passed 4+5+4; the scoped scheduler group passed 6, including the independent actual limit/drain proof (259 terminal records, including recorded capacity refusal and the final dropped handle, with pins drained); exact Rust native marker test passed 1. Static comparison of all four A fixtures preserves the previous control/assertion bodies.
- Migrated `workers`, `limit_drain`, `join` passed source VM, freshly built cold archive with source copies moved away, and actual self-linked Win64 PE. The existing gated checks hold 128 waits at the original OS thread identities: 20→20 in VM and cold archive, 2→2 in Win64 PE. Arc refcount returns to baseline, the 257th admission is refused, the discarded handle completes its scope drain, and expected trap diagnostics match the control byte-for-byte. The cold script recognizes exactly one expected archive-install line; it does not discard error diagnostics.
- Same candidate with capability off: checker/int32/archive groups passed 4+5+4. Legacy source and default Win64 PE worker, capacity and Join fixtures all passed; the actual emitted ABI 3 package was rejected before installation. Disabled CLI SHA-256: `8e20cfb00507f91f3b158a7685101b5395e24847e2be9c256ca094d4b5fa24c2`. No new Wang process was left by either run.
- Earlier isolated race plus this group gives four migrated fixtures out of the 29 inventoried, not a public default cutover. No whole-repository, platform, multi-site, or general Task result contract is signed off by these receipts.
