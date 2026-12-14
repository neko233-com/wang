# Seeded scoped selection on Win64

Isolated Foshan x64 checkout based on 21bd81be716e3958b15b375ce1d3467972beb072, shared source 557e7b33cddb2169045b54c5e5ebf3e24993438b, checked API e4ddcd8be9537d102790d19267b81acde1f948ba. Disabled by default. OpenSpec strict validation is limited to this change.

One MSVC 14.44 x64 probe: PID 85008 exited 0 within ten seconds, stderr empty, no owned PID or executable left. SHA-256 41B1D5FB7B224EA0751602E9D84CFEC61698437A7B4481506D76715575C85EEA. Twelve directed schedules:

- Four normal or parent-cancelled cases cover both selected arms. At the first and elected gates the one live frame had no thread, only the expected Task linked a waiter, and no loser signal, cancellation or worker appeared. Successful traces were 124 or 134 with three worker starts. Cancelling while parked stopped at 1 with one worker start.
- Three malformed callbacks inverted the PC, changed the choice or replaced a capture. None acquired a second worker or an arm waiter. Invalid seed, width, owner, edge, sink, slot, callback and repeat-start controls refused the transfer.
- Four incomplete callbacks stopped before taking the seed, publishing the observer, acknowledging it or issuing the first marker. A real cap of 256 occupied resume tickets exercised the fifth failure schedule. A committed handle remained readable, the rejected observer was genuinely Failed and the actual 10 preceded an empty closed marker read. No fake 1. A harness first-cause check simulates the generated driver's close edge, not the generated assertion itself.
- Every real frame released exactly once, with no pending worker, linked dormant frame, outstanding child or allocation beyond the expected process-lifetime Task records after drain.

The private context suffix is 96 bytes on Win64: seed at byte 80 and module-local observer thunk identity at 88. The regular context, public ABI and channel layout are unchanged. The ordinary gated/release workers and shared ready channel keep their current behavior. An OS failure to install TLS in an ordinary gated worker, which could block a later cancellation, was not simulated or fixed. A general solution needs a separate ordinary-launch admission protocol that can refuse unsafe entry without breaking shared ready senders.

Reproduce in x64 developer PowerShell 7 from the checkout root:

~~~powershell
$dest = [IO.Directory]::CreateDirectory((Join-Path $PWD ('build/unit-select-scope/' + [guid]::NewGuid().ToString('N')))).FullName
$exe = Join-Path $dest 'unit-select-scope.exe'
cl.exe /nologo /O2 /Gy /Gw /GS- /Zl /Brepro /TC /std:c11 "/Fo$dest\unit-select-scope.obj" "/Fe$exe" crates/wang-aot/tests/fixtures/windows_unit_select_scope.c /link /NODEFAULTLIB /ENTRY:mainCRTStartup /SUBSYSTEM:CONSOLE /OPT:REF kernel32.lib libvcruntime.lib libcmt.lib
if ($LASTEXITCODE) { throw 'Probe build failed' }
$info = [Diagnostics.ProcessStartInfo]::new($exe)
$info.UseShellExecute = $false
$info.CreateNoWindow = $true
$info.RedirectStandardError = $true
[void]$info.Environment.Remove('WANG_AOT_MEMSTATS')
$p = [Diagnostics.Process]::Start($info)
$owned = $p.Id
try {
    "Owned PID=$owned"
    if (!$p.WaitForExit(10000)) { throw 'Probe timeout' }
    "PID=$owned code=$($p.ExitCode) SHA256=$((Get-FileHash -LiteralPath $exe).Hash)"
    $errlines = $p.StandardError.ReadToEnd()
    "stderr=$errlines"
    if ($p.ExitCode) { throw "Failed on fixture line $($p.ExitCode)" }
} finally {
    if (!$p.HasExited) { $p.Kill($true); $p.WaitForExit() }
    $p.Dispose()
    if (Get-Process -Id $owned -ErrorAction SilentlyContinue) { throw 'PID still present' }
    $left = @(Get-CimInstance Win32_Process -Filter "Name = 'unit-select-scope.exe'" | Where-Object ExecutablePath -eq $exe)
    "owned_live=$($left.Count)"
    if($left.Count) { throw 'Owned process not reaped' }
}
~~~

In the coordinated tree only, with the shared checker, fixture and rebuilt embedded object:

~~~powershell
$env:WANG_P01_TYPED_ASYNC = '1'
cargo test -j 2 -p wang-aot --lib typed_select_scope::seeded_selection_requires_checked_roles_start_and_ordered_arm -- --ignored --exact --test-threads=1
~~~

The checked Wang source, cold archive and self-linked Windows executable must independently print "100 conditional scope races" and pass every assertion. No Rust compilation, production object rebuild or actual Wang run is claimed by the C probe.
