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

## Foshan integrated B2 receipt

- Code reviewed and run at 410c7a6349463660a949ce0cb3eb1e322d0eacba. Experimental COFF SHA-256 55D3FB5D8946041147A1DADB771766601863D6B85A650DE647C3D47C739F17C9; opt-in CLI 9819703BBAC18A6BCBA39D60ABF63EE106B54D84E742C30D05CD9D17DF8237E4; same-source flag-off CLI 622C1DE486B9EAC709AB5CAB4C91325A0CCF7E090EABDA5008001F089355C6F9.
- Windows-only local focused Rust: 4 signed/scoped child, 11 source Unit, 6 archive, 2 graph, 8 scheduler, 5 native lowering tests (36 total). The same-source flag-off checks passed 4 + 11 + 6. The independent MSVC probe authenticated each captured target, cancellation and stale ticket before this combined check.
- Both migrated fixtures passed source VM, separate built archive without the loose source, and self-linked Win64 PE. The cold harness removes only the exact ordinary install notification from the comparison. The chain printed two expected summary lines with precisely two intended divide-by-zero task diagnostics; chain_workers printed only its release marker after all gates. No new process was left running after each group. The three gated PCs measured VM 20/20/20, cold 20/20/20, and native 4/3/2 with no newly created thread ID at those stages.
- The unchanged one- and two-site comparison fixtures passed VM and PE, plus targeted deadline behavior and signed int32 output of 7. Both original legacy chain fixtures passed VM and native with the flag off. ABI2 rejected the real B2 archive before parsing or installation; the prior B1 ABI3 reader rejected it during source reproof at the driver launch, before installation and without reaching PC3. These are separate compatibility checks.
- Two fixtures are added to the B1 inventory (9 of 29 continuations migrated in laboratory sources). No change to default activation, published ABI, main, full Windows or any cross-platform gate. Eight-PC B3 and the remaining inventory are not covered by this receipt.
