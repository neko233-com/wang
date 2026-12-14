# Win64 shared scope descriptor

Foshan x64 MSVC 14.44.35228.0, isolated base `cdb77f12dca754d3522fc3b8f1b63cae3a519598`. One probe exit 0 within 10 seconds, PID 41712 reaped, remaining probe processes 0. SHA-256 `3FBD7458F3FC585808B02CED6D958CA674794E41C8C4E7928C4FC0411F6BAF24`.

The updated probe reran all six inline handoff cases and their six owned variants: successful completion, parent cancellation, injected TLS failure, missing Send before and after child admission, and saturation by 256 real dormant tickets. A thirteenth case cancelled the parked observer via its parent's actual token without setting an explicit owner cancellation flag. It also checked failed thread creation, malformed token/owner/width combinations, stale private descriptors, duplicate registrations and normal scoped tokens.

The synchronized ownership implementation from `ownership_runtime.inc` observed the root plus one child retain after the parent returned, then just the root after drain. The dedicated no-TLS arm disposed of the parent retain without executing its body. Allocation deltas exclude process-lifetime registry records; there were no remaining pending or dormant tickets. The C callbacks stand in for generated code.

Run from the repository root in an x64 MSVC developer PowerShell 7 session:

~~~powershell
$base = [IO.Directory]::CreateDirectory((Join-Path $PWD ('build/unit-owned-scope/' + [guid]::NewGuid().ToString('N')))).FullName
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

After rebuilding the embedded object with the same source, run the separate gated compiler checks under the bounded supervisor:

~~~powershell
$env:WANG_P01_TYPED_ASYNC = '1'
cargo test -j 2 -p wang-aot --lib typed_scope::unit_scope_ -- --ignored --test-threads=1
~~~

## Integrated Foshan C2 receipt

- Exact tested source d274130a05a58452bf6643b4e14f3b8e90e972ac, Win64 COFF SHA-256 2C6A1AD47E9FB62064A2634E55DCD9047CBFD9FB2EE0C6D690CC3DF776711EA1. Experimental CLI B5E9B2B1E5A75A7F29078B17CA040521D22CFF823C8C7E5D69A5793A4CB06713 and same-source flag-off CLI D6F8D11E2431EBD65E9223802761DDA1C760EAF50A06A92F6C7F39CA4CE1277D.
- Windows focused enabled checks: 18 source, 9 cold admission, 2 scoped VM and 2 Win64 lowering. A separate MSVC run checked C1/C2 ownership and release accounting, TLS and prepublication failure, cancellation, authentic observer delivery under capacity refusal, and previous controls. The lexical Arc proof accepts exactly the shared fresh literal definition in the known typed role without replacing the handle; the unchanged frozen source and width, cast, alias and proof mutation contrasts were checked.
- Three original exercise_scope modes passed source VM, a separately created archive with loose source moved away and genuine self-linked Win64 PE: parent drains the observer, parent cancellation wakes it, and a real token wakes it. The target remains independent and the Arc count returns to baseline. The earlier C1 100-race program also passed source VM, cold and PE under the shared descriptor.
- Same-source flag-off focused 18 + 9 passed, and the original scope / scope_race fixture pair passed in VM and PE. No new residual Wang process; older C1 ABI3 refused the new file during source reproof before installation and ABI2 refused it before parsing. No public ABI, activation, main, or other platform changed.
- C2 here covers only exercise_scope, not resumed children, multi-observer failure or ancestor-cycle behavior in the full original scope. Do not register another fully migrated legacy fixture or claim production signoff.
