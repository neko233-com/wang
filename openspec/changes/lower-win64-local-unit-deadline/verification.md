# Focused Win64 evidence

Isolated parent df9b6bd3e74bed4b1c7dd9c3a8e272574533125a, FOSHAN, x64 MSVC 14.44.35207. One private 10 s Job: PID 50940, assigned, code 0, empty stderr, Job closed and owned_live=0.

SHA-256 at the private test run (working-tree line endings):
- runtime.c: FA745CEE8C1E5E86ADD2BF7948A40FA9E14F12664DF62326530B54FE6D58AB0F
- windows_local_unit_deadline.c: D6026FA4AF20150AE0018520A330C4A676902AD7865B0AE9C6A037388D3D5952
- Private test EXE: CEC44488A4396C3CE5C2F05796A7182D650ECE57DA18DF606B0520FE91FC7288

The nine runtime paths cover zero, 40, 60001, -1, cancellation of the parked activation, separate cancellation of just its timer, a mismatched duration action, and the old bit-38 success/failure controls. Thirteen malformed registration cases refuse before transfer. The release count is one per accepted frame. An independent timer stays live until separately cancelled in both cancellation cases. At drain all pending workers, timer queue nodes, live resumptions, dormant tickets, service handles and signals are gone. Allocation balance after the channel baseline equals the 19 retained process-lifetime Task records.

The C fixture substitutes a private callback and an owner receipt. It is not a generated-code, Arc, source, Wang archive or default-PE test. The linked child cancellation control is a private test case, not a new source-level cancellation operation.

## Reproduce the private C probe

From the repository root under pwsh 7:

```powershell
$ErrorActionPreference = 'Stop'
$vs=Join-Path ([Environment]::GetFolderPath('ProgramFiles')) 'Microsoft Visual Studio\2022\Community\Common7\Tools\Launch-VsDevShell.ps1'
& $vs -Arch amd64 -HostArch amd64 -SkipAutomaticLocation | Out-Null
(Get-Command cl.exe).Source
$dest = [IO.Directory]::CreateDirectory((Join-Path $PWD ('build/local-unit-deadline/' + [guid]::NewGuid().ToString('N')))).FullName
$exe = Join-Path $dest 'local-unit-deadline.exe'
cl.exe /nologo /O2 /Gy /Gw /GS- /Zl /Brepro /TC /std:c11 "/Fo$dest\local-unit-deadline.obj" "/Fe$exe" crates/wang-aot/tests/fixtures/windows_local_unit_deadline.c /link /NODEFAULTLIB /ENTRY:mainCRTStartup /SUBSYSTEM:CONSOLE /OPT:REF kernel32.lib libvcruntime.lib libcmt.lib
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
    $left = @(Get-CimInstance Win32_Process -Filter "Name = 'local-unit-deadline.exe'" | Where-Object ExecutablePath -eq $exe)
    "owned_live=$($left.Count)"
    if($left.Count) { throw 'Owned process not reaped' }
}
```

## Integration gate, separate from C evidence

Requires the checked fixture in 067e18595bc63ea76a949d1dd9c6324989c5cb5e, matching front end and VM, and a freshly generated private runtime-fs COFF. No hosted override. In the integration lane:

```powershell
$env:WANG_P01_TYPED_ASYNC = '1'
cargo test -j 2 -p wang-aot --lib typed_local_deadline::produced_unit_deadline_requires_its_prologue_and_joined_receipt -- --ignored --exact
```

Exercise the same guarded source through the VM, cold archive and default Win64 PE. Require the three prologues once each, 233/233/-1 receipts, completed/completed/failed statuses, matching owner counts and no extra output. Check old Boolean and external timer controls independently. Do not infer any scoped launch or cross-platform support.

Combined E2 integration: see [the shared Windows evidence](../check-unit-local-deadline/verification.md#combined-windows-evidence-e2-only) for the exact tested tree, freestanding COFF, focused lowering check and VM, cold-package and self-linked image controls.
