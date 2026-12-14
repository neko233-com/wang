# Windows x64 native checks

Isolated baseline `9ec569e8bef17c4f0ea7c87fd8af55cd5b83dd65`, initial native sources `ba708ffb133ec90ae36b3d0bde833d13a8dc8695`. This note separates direct C evidence from the coordinated compiler build.

## Scheduler probe

Run from an x64 MSVC developer PowerShell 7.4+ session in the repository root. The white-box fixture includes the production freestanding source. Only this probe uses the MSVC linker and static support libraries; it is not evidence of the default Wang linker by itself.

~~~powershell
$base = [IO.Directory]::CreateDirectory((Join-Path $PWD ('build/child-i32/' + [guid]::NewGuid().ToString('N')))).FullName
$exe = Join-Path $base 'child.exe'
cl.exe /nologo /O2 /Gy /Gw /GS- /Zl /Brepro /TC /std:c11 "/Fo$base\child.obj" "/Fe$exe" crates/wang-aot/tests/fixtures/windows_child_i32.c /link /NODEFAULTLIB /ENTRY:mainCRTStartup /SUBSYSTEM:CONSOLE /OPT:REF kernel32.lib libvcruntime.lib libcmt.lib
if ($LASTEXITCODE) { throw 'Cannot build child probe' }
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

Foshan, MSVC 19.44.35228.0, exit 0. Initial probe SHA-256 `b54884008e65d648b07b2467f2bbdce20de675b1f6c7f470bd9c33b2cf86b061`. The fixture checks:

- the actual arm/finish functions under their heap gate in both orders, with a live descendant and failure plus cancellation after staging;
- the ordinary dispatcher and TLS with signed minimum, -1, zero and maximum, gated success, target cancellation, failure, cancelled observer and capacity rejection;
- one caller prologue, exactly one admitted producer body (zero for rejection), exact callback and capture cleanup counts, no replay, no stale queue/ticket, and invalid descriptor rejection;
- zero net private allocations after both pins retire. The existing caller registry retains its ordinary handle; this is not a registry reclamation claim.

The owned probe process exited before the deadline. PID and worktree-scoped checks found no remaining process. No full gate, remote CI, hosted execution or cross-platform testing.
