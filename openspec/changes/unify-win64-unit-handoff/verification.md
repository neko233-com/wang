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
