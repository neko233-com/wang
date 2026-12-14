#requires -Version 7.4
$ErrorActionPreference = 'Stop'
$PSNativeCommandUseErrorActionPreference = $true
if (!$IsWindows -or [Runtime.InteropServices.RuntimeInformation]::ProcessArchitecture -ne 'X64') {
    throw 'The private deadline prototype is Windows x64 only.'
}
$root = (Resolve-Path -LiteralPath "$PSScriptRoot/..").Path
$toolScript = Join-Path $root 'scripts/verify-main.ps1'
$tokens = $null
$errors = $null
$syntax = [Management.Automation.Language.Parser]::ParseFile($toolScript, [ref]$tokens, [ref]$errors)
if ($errors) { throw 'Cannot parse the local MSVC setup' }
$setup = $syntax.Find({
    param($Node)
    $Node -is [Management.Automation.Language.FunctionDefinitionAst] -and $Node.Name -eq 'Initialize-LocalTools'
}, $true)
if (!$setup) { throw 'Cannot find the local MSVC setup' }
. ([ScriptBlock]::Create($setup.Extent.Text))
Initialize-LocalTools
Push-Location -LiteralPath $root
try {
    $out = [IO.Directory]::CreateDirectory((Join-Path $root 'build/timer-queue')).FullName
    cargo test -p wang-core --lib timer_queue::tests -- --nocapture
    cargo test -p wang-core --lib private_deadlines_feed_the_vm_task_scope_and_resume_queue -- --nocapture

    $fixture = Join-Path $root 'crates/wang-aot/tests/fixtures/private_deadline_runtime.c'
    $stack = Join-Path $root 'crates/wang-aot/src/chkstk.asm'
    $obj = Join-Path $out 'private_deadline_runtime.obj'
    $stackObj = Join-Path $out 'private_deadline_chkstk.obj'
    cl.exe /nologo /O2 /Gy /Gw /GS- /Zl /Brepro /TC /c $fixture "/Fo$obj"
    ml64.exe /nologo /c "/Fo$stackObj" $stack
    pwsh -NoProfile -File scripts/build-aot-runtime.ps1
    cargo test -p wang-aot --lib self_link_private_deadline_probe -- --ignored --nocapture

    $exe=(Resolve-Path -LiteralPath 'build/timer-queue/private_deadline_runtime.exe').Path
    $si=[Diagnostics.ProcessStartInfo]::new($exe)
    $si.UseShellExecute=$false; $si.CreateNoWindow=$true
    $si.RedirectStandardInput=$true; $si.RedirectStandardOutput=$true; $si.RedirectStandardError=$true
    $p=[Diagnostics.Process]::Start($si)
    function Marker($wanted) {
        $read=$p.StandardOutput.ReadLineAsync()
        if (!$read.Wait(5000)) { throw "timed out: $wanted" }
        if ($read.Result -cne $wanted) {
            $extra=if ($p.HasExited) { "exit=$($p.ExitCode), stderr=$($p.StandardError.ReadToEnd())" } else { 'running' }
            throw "wanted $wanted, got $($read.Result): $extra"
        }
    }
    function Ids {
        $p.Refresh()
        @($p.Threads | ForEach-Object { $_.Id } | Sort-Object)
    }
    try {
        Marker '100'; $before=@(Ids)
        $p.StandardInput.BaseStream.WriteByte(97); $p.StandardInput.BaseStream.Flush()
        Marker '101'; $during=@(Ids)
        $p.StandardInput.BaseStream.WriteByte(98); $p.StandardInput.BaseStream.Flush()
        Marker '102'; $after=@(Ids)
        $p.StandardInput.BaseStream.WriteByte(99); $p.StandardInput.BaseStream.Flush()
        Marker '103'
        if (!$p.WaitForExit(5000) -or $p.ExitCode -ne 0 -or $p.StandardError.ReadToEnd() -ne '' -or $p.StandardOutput.ReadToEnd() -ne '') { throw "unexpected private deadline process outcome" }
        if ($before.Count -ne 1 -or $during.Count -ne 2 -or $after.Count -ne 1 -or $before[0] -cne $after[0] -or $before[0] -notin $during) { throw 'reactor max/idle ownership was not exact' }
        "self-linked freestanding PE: exact 100 101 102 103; OS threads $($before.Count) -> $($during.Count) -> $($after.Count)"
    } finally {
        if (!$p.HasExited) { $p.Kill($true) }
        $p.Dispose()
    }
} finally { Pop-Location }
