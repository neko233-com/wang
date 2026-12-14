# Scheduled Unit private Win64 verification

Base `04f726c2bc7e27cd268b8d2b697c5fbde2ccee5e`, separate checker `9e7f6b4daa6a15ee2094f8f758d3705c709918b3` and fixture `f741f24baacf874aceed197cebf10781b21df873`. FOSHAN, pwsh 7, MSVC 14.44.35207 x64.

One private C probe process, Job assigned, 10 s deadline. PID 28896, exit 0, stderr empty, no surviving PID or process at the owned executable path. SHA-256 `822710D8D54F0187CBC5F87CB678A7013A00449661AA4F1B4E394B537CD36A53`.

- Real scheduler, stand-ins for generated callbacks: four gated Tasks for the previous parity route (sum 2) and the explicit right/right/left/left route (sum 4). The prior negative test for secondary mask 3 now uses unsupported mask 5; mask 3 is this new checked route.
- The linked child reached PC2 with only the independent third Task holding a waiter. The owner body had returned, with neither context nor thread left. Cancelling that owner drained the child without affecting the held Task; the latter completed normally after explicit release.
- Simulated TLS write failure and reported success with an empty readback each skipped the parent body. The simulation is local to the C test, not evidence of a real OS failure. A mismatched thunk could not register. Cancellation before admission preserved cancellation. At full real capacity (256 dormant frames), the child's genuine failure propagated to the owner.
- Rejected bad roles, aliases, missing or terminal captures, wrong marker, swapped identities and duplicates. All scenarios ended with no remaining worker, frame or wait-list entry. Only handled Task records remained in the process-lifetime registry.

## Reproduction

From the isolated repository root in pwsh 7:

```powershell
$ErrorActionPreference = 'Stop'
$vs=Join-Path ([Environment]::GetFolderPath('ProgramFiles')) 'Microsoft Visual Studio\2022\Community\Common7\Tools\Launch-VsDevShell.ps1'
& $vs -Arch amd64 -HostArch amd64 -SkipAutomaticLocation | Out-Null
(Get-Command cl.exe).Source
$dest = [IO.Directory]::CreateDirectory((Join-Path $PWD ('build/unit-scheduled/' + [guid]::NewGuid().ToString('N')))).FullName
$exe = Join-Path $dest 'unit-scheduled.exe'
cl.exe /nologo /O2 /Gy /Gw /GS- /Zl /Brepro /TC /std:c11 "/Fo$dest\unit-scheduled.obj" "/Fe$exe" crates/wang-aot/tests/fixtures/windows_unit_scheduled.c /link /NODEFAULTLIB /ENTRY:mainCRTStartup /SUBSYSTEM:CONSOLE /OPT:REF kernel32.lib libvcruntime.lib libcmt.lib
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
    if ($errlines -cne "") {throw "wrong diagnostic"}
} finally {
    [void][WangPrivate.Probe]::TerminateJobObject($job,1)
    if ($p -and !$p.HasExited) { $p.Kill($true); $p.WaitForExit() }
    if ($p) { $p.Dispose() }
    if (![WangPrivate.Probe]::CloseHandle($job)) { throw 'Job not closed' }
    if (Get-Process -Id $owned -ErrorAction SilentlyContinue) { throw 'PID still present' }
    $left = @(Get-CimInstance Win32_Process -Filter "Name = 'unit-scheduled.exe'" | Where-Object ExecutablePath -eq $exe)
    "owned_live=$($left.Count)"
    if($left.Count) { throw 'Owned process not reaped' }
}
```

The focused Rust files passed rustfmt checks. The existing large `lib.rs` was parse-checked with `rustfmt --edition 2021 --config skip_children=true --emit stdout` only. Validate with `openspec validate lower-win64-unit-scheduled --strict`.

## Separate combined gate

This probe does not execute Wang or rebuild the production COFF. With the shared checker, VM and matching local runtime, build the opt-in compiler with `WANG_P01_TYPED_ASYNC=1`; run `cargo test -j 2 -p wang-aot --lib typed_scheduled:: -- --ignored --test-threads=1` and the prior `typed_unit::counted::parity::` control. Independently check the source, rechecked archive, default Win64 PE and flag-off behavior. In the gated PE the second alternate marker must precede inherited cancellation, with only the main and held threads left before release.
