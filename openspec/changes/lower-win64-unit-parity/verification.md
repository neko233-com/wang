# Direct parity Unit range, private Win64 evidence

Base `01dce3011a571a56aa74ab992abbf682f4b1f249`, shared fixture `e73d07604c66fc5b08e02e27c3ad08807595299d` (separate checker candidate). FOSHAN, pwsh 7, MSVC 14.44.35207, x64. This is a C source probe with a stand-in generated callback; it does not certify Wang execution or a production object.

One 10 s isolated Job: PID 49328, assigned, exit 0, no surviving PID or process at the owned executable path. SHA-256 `765BE6FF2E4A0BBFE13DE1725BF5DFDD5475502A4F620F84DEED69CD8D288547`. The injected first fault emitted only `wang: task panic: division by zero` and LF.

- Nine scheduler cases: ordinary even/odd progression and a right-first completion, dormant and precommit cancellation, early exit, stale cursor, altered capture, invalid signed width and injected fault. Success committed -10, 1, -11 and 2 in that order. A waiting worker did not exist on either arm. The unselected terminal caused no new dispatch. One release and no surviving frame or pending worker; the registered Task handle remains valid by design.
- Eighteen rejected admissions, including repeated left/right handle, missing or unregistered captures, noncanonical schedules, wrong guard, scope, reserved bits, trips, alternate slot, width, edge and the prior guarded signed-permission boundary. A copied ticket rejected the other target and an out-of-bounds budget.

## Reproduction

From the isolated repository root in pwsh 7:

```powershell
$ErrorActionPreference = 'Stop'
$vs=Join-Path ([Environment]::GetFolderPath('ProgramFiles')) 'Microsoft Visual Studio\2022\Community\Common7\Tools\Launch-VsDevShell.ps1'
& $vs -Arch amd64 -HostArch amd64 -SkipAutomaticLocation | Out-Null
(Get-Command cl.exe).Source
$dest = [IO.Directory]::CreateDirectory((Join-Path $PWD ('build/unit-parity/' + [guid]::NewGuid().ToString('N')))).FullName
$exe = Join-Path $dest 'unit-parity.exe'
cl.exe /nologo /O2 /Gy /Gw /GS- /Zl /Brepro /TC /std:c11 "/Fo$dest\unit-parity.obj" "/Fe$exe" crates/wang-aot/tests/fixtures/windows_unit_parity.c /link /NODEFAULTLIB /ENTRY:mainCRTStartup /SUBSYSTEM:CONSOLE /OPT:REF kernel32.lib libvcruntime.lib libcmt.lib
if ($LASTEXITCODE) { throw 'Probe build failed' }
$info = [Diagnostics.ProcessStartInfo]::new($exe)
$info.UseShellExecute = $false
$info.CreateNoWindow = $true
$info.RedirectStandardError = $true
[void]$info.Environment.Remove('WANG_AOT_MEMSTATS')
Add-Type -Name Probe -Namespace WangPrivate -MemberDefinition '
[System.Runtime.InteropServices.DllImport("kernel32.dll")]
public static extern IntPtr CreateJobObjectW(IntPtr security,IntPtr name);
[System.Runtime.InteropServices.DllImport("kernel32.dll")]
public static extern bool AssignProcessToJobObject(IntPtr job,IntPtr process);
[System.Runtime.InteropServices.DllImport("kernel32.dll")]
public static extern bool TerminateJobObject(IntPtr job,uint code);
[System.Runtime.InteropServices.DllImport("kernel32.dll")]
public static extern bool CloseHandle(IntPtr handle);'
$job = [WangPrivate.Probe]::CreateJobObjectW([IntPtr]::Zero,[IntPtr]::Zero)
if (!$job) { throw 'No private job' }
$p = $null
try {
    $p = [Diagnostics.Process]::Start($info)
    $owned = $p.Id
    $assigned = [WangPrivate.Probe]::AssignProcessToJobObject($job, $p.Handle)
    if (!$assigned -and !$p.HasExited) { throw 'Cannot own probe' }
    "Owned PID=$owned Job=$assigned"
    if (!$p.WaitForExit(10000)) { throw 'Probe timeout' }
    "PID=$owned code=$($p.ExitCode) SHA256=$((Get-FileHash -LiteralPath $exe).Hash)"
    $errlines = $p.StandardError.ReadToEnd()
    "stderr=$errlines"
    if ($p.ExitCode) { throw "Failed on fixture line $($p.ExitCode)" }
    if ($errlines -cne "wang: task panic: division by zero`n") {throw "wrong diagnostic"}
} finally {
    [void][WangPrivate.Probe]::TerminateJobObject($job,1)
    if ($p -and !$p.HasExited) { $p.Kill($true); $p.WaitForExit() }
    if ($p) { $p.Dispose() }
    if (![WangPrivate.Probe]::CloseHandle($job)) { throw 'Job not closed' }
    if (Get-Process -Id $owned -ErrorAction SilentlyContinue) { throw 'PID still present' }
    $left = @(Get-CimInstance Win32_Process -Filter "Name = 'unit-parity.exe'" | Where-Object ExecutablePath -eq $exe)
    "owned_live=$($left.Count)"
    if($left.Count) { throw 'Owned process not reaped' }
}
```

Rust formatting: `rustfmt --edition 2021 --config skip_children=true --check crates/wang-aot/src/typed_unit/counted.rs crates/wang-aot/src/typed_unit/counted/parity.rs`. Validate with `openspec validate lower-win64-unit-parity --strict`.

## Separate integration gate, not run by this source lane

With the shared fixture, checker and VM, matching freshly generated local runtime object and opt-in compiler (`WANG_P01_TYPED_ASYNC=1`), run `cargo test -j 2 -p wang-aot --lib typed_unit::counted::parity:: -- --ignored --test-threads=1`. The real source, rechecked archive and Win64 PE must satisfy the gated alternating transcript and dormant worker count, retaining the default-off control. Neither an explicit schedule nor a scoped launch is part of this change.
