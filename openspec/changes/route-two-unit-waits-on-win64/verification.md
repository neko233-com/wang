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

## Foshan Windows x64 combined B1 receipts — isolated, never default

- Tested code `af3df87a8def3a602c1562e6cc61afe5c1ecc9d3`; MSVC runtime COFF SHA-256 `0901ea81c4aef4f6ef6e20e84667427759d1291015a3b2177b914364003b56c4`. Enabled CLI SHA-256 `9b4f0da52ca1f35bd7731326df0bdc1c84901cc08a4dd1f1c31bcee4cd4e9d14`.
- Targeted enabled Rust checks: 4 retained child checker, 8 Unit checker, 5 archive, 1 mutation test (19 invalid graph variants), 7 scheduler incl per-PC ticket/release with spills, and 3 native descriptor tests, all passed. The bounded C-only companion tests additionally exercise control dispatch, release, same-handle rebinding, ordinary Join/i32 and full 12-slot sentinels, but C is not the language result.
- Actual `two_joins`, `two_race`, `two_workers` passed in source VM, cold ABI3 (loose source moved out of path), and fresh default self-linked Win64 PE. Exact output, failure/cancellation and Arc assertions from the controls remained. Second gated PC thread inventory was VM 20→20, cold 20→20 and PE 3→2 (first worker actually left). A controls `join`, `limit_drain`, `workers` passed both source VM and PE. The existing deadline control and original signed int32 output 7 were independently run on the identical enabled CLI, in VM and PE.
- Same code with the flag off: three scoped groups 4+8+5 passed, old A/B samples all passed in VM and PE, and the actual emitted B1 archive was rejected by the ABI2 reader before parse/install. Historical enabled A-only ABI3 CLI rejected that same package at semantic recheck (unproved sites) before installation. No newly residual owned processes across the scoped checks.
- This seals the three selected B1 fixtures, not B2/B3, general task results, public default activation, full repository or another platform. Existing source controls and public ABI policy are unchanged.
