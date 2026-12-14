# Win64 nested drain probe

Foshan x64 MSVC 14.44.35228.0. Base `067a367b480abbdd02154c789df3c374a68fc8a9`; checked IR and single shared source to integrate separately (`5c9eef73dc6c5a173df44f284a3aab09aeec9540`).

One freestanding C probe exited 0 inside 10 seconds. PID 102404 was reaped, remaining owned processes 0. SHA-256 `9658D721BCFAB10D25ABF0C99076D565EABCCEE298C5A79561AFB11C6F0DB826`.

The ten cases exercise ordinary descendant drain, scoped cancellation, failed scope TLS, missing parent start, failed parent thread or TLS, missing leaf start, missing publication after a real leaf registration, and 256/255 existing dormant tickets causing parent/leaf capacity failure respectively. The leaf-only rejection still announces one real failed registration. Wrong route, owner, second argument, extra word, duplicate admission and release-only publication were rejected. In the parked case the outer scope and parent had each returned with exactly one descendant, and the leaf had no worker. No new active tickets or non-registry allocations remained after each case.

**Limit:** C substitutes the generated callbacks, the root gate close and selected OS failure edges. This is scheduler evidence, not execution of generated root cleanup. The compiler keeps the actual AssertEq on a closed receiver, first closing only the previously evaluated certified gate; a launch failure instead retains its admission diagnostic. No unrelated channels or target cancellation are involved.

From the root of the detached checkout in a VS x64 developer PowerShell 7:

~~~powershell
$dest = [IO.Directory]::CreateDirectory((Join-Path $PWD ('build/unit-drain/' + [guid]::NewGuid().ToString('N')))).FullName
$exe = Join-Path $dest 'unit-drain.exe'
cl.exe /nologo /O2 /Gy /Gw /GS- /Zl /Brepro /TC /std:c11 "/Fo$dest\unit-drain.obj" "/Fe$exe" crates/wang-aot/tests/fixtures/windows_unit_drain.c /link /NODEFAULTLIB /ENTRY:mainCRTStartup /SUBSYSTEM:CONSOLE /OPT:REF kernel32.lib libvcruntime.lib libcmt.lib
if ($LASTEXITCODE) { throw 'Probe build failed' }
$info = [Diagnostics.ProcessStartInfo]::new($exe)
$info.UseShellExecute = $false
$info.CreateNoWindow = $true
[void]$info.Environment.Remove('WANG_AOT_MEMSTATS')
$p = [Diagnostics.Process]::Start($info)
$owned = $p.Id
try {
    if (!$p.WaitForExit(10000)) { throw 'Probe timeout' }
    "PID=$owned code=$($p.ExitCode) SHA256=$((Get-FileHash -LiteralPath $exe).Hash)"
    if ($p.ExitCode) { throw "Failed on fixture line $($p.ExitCode)" }
} finally {
    if (!$p.HasExited) { $p.Kill($true); $p.WaitForExit() }
    $p.Dispose()
    if (Get-Process -Id $owned -ErrorAction SilentlyContinue) { throw 'PID still present' }
    $left = @(Get-CimInstance Win32_Process -Filter "Name = 'unit-drain.exe'" | Where-Object ExecutablePath -eq $exe)
    "owned_live=$($left.Count)"
    if($left.Count) { throw 'Owned process not reaped' }
}
~~~

After regenerating the embedded object in the integrated tree, run the compiler test under the bounded supervisor:

~~~powershell
$env:WANG_P01_TYPED_ASYNC = '1'
cargo test -j 2 -p wang-aot --lib typed_drain::unit_drain_binds_callback_ready_pc_and_single_task_leaf -- --ignored --exact --test-threads=1
~~~

The agreed `typed_unit_scope_drain.wang.txt` must produce `main-return before scope` then `scope drained nested frame` in the source VM, cold archive and real self-linked PE. Flag-off and prior inline/owned/maximum controls remain integration gates. No default or public change is claimed.
