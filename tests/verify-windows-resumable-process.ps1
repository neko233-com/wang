#requires -Version 7.4
# Focused process-contract test: no Wang build, repo-wide discovery or permanent services.
$ErrorActionPreference = 'Stop'
if (!$IsWindows -or [Runtime.InteropServices.RuntimeInformation]::ProcessArchitecture -ne 'X64') {
    throw 'Resumable process checks require Windows x64.'
}
$script = Join-Path $PSScriptRoot '../scripts/verify-windows-resumable-tasks.ps1'
$tokens = $null; $errors = $null
$syntax = [Management.Automation.Language.Parser]::ParseFile($script, [ref]$tokens, [ref]$errors)
if ($errors) { throw "Could not parse resumable test harness: $errors" }
# Import only the helpers, never the default all-fixture entry point.
foreach ($name in 'Initialize-ResumableJob', 'Get-ResumableLaunchMode', 'Launch', 'Stop-Child', 'Remaining-Ms', 'Read-Marker', 'Complete', 'Invoke-ResumableBuild') {
    $definition = $syntax.Find({
        param($node)
        $node -is [Management.Automation.Language.FunctionDefinitionAst] -and $node.Name -eq $name
    }, $true)
    if (!$definition) { throw "Missing test helper $name" }
    . ([ScriptBlock]::Create($definition.Extent.Text))
}
$lf = [string][char]10
$shell = [Environment]::ProcessPath
$work = (Resolve-Path -LiteralPath $PSScriptRoot).Path
$flags = @('-NoLogo', '-NoProfile', '-NonInteractive', '-Command')
function Expect-Failure([scriptblock]$Action, [string]$Message) {
    try { & $Action } catch {
        if ($_.Exception.Message -notlike "*$Message*") { throw }
        return
    }
    throw "Expected failure: $Message"
}

# Exercise discovery without requiring another PowerShell installation. A
# mixed API must fail closed instead of silently choosing the legacy path.
class FakeSuspensionInfo { [bool]$StartSuspended }
class FakeResumeHandle { [void]Resume() {} }
if ((Get-ResumableLaunchMode ([object]) ([object])) -ne 'PostStart' -or
    (Get-ResumableLaunchMode ([FakeSuspensionInfo]) ([FakeResumeHandle])) -ne 'BeforeExecution') {
    throw 'Unexpected launch capability selection.'
}
Expect-Failure { Get-ResumableLaunchMode ([FakeSuspensionInfo]) ([object]) } 'Incomplete suspended-process support'
Expect-Failure { Get-ResumableLaunchMode ([object]) ([FakeResumeHandle]) } 'Incomplete suspended-process support'
$launchMode = Get-ResumableLaunchMode
if ([Environment]::Version.Major -ge 11 -and $launchMode -ne 'BeforeExecution') {
    throw 'This runtime should support enrollment before execution.'
}

# These helpers also self-expire if a regression breaks the earlier gate timeout.
$sleeping = $flags + '[Threading.Thread]::Sleep(15000)'
Expect-Failure { Invoke-ResumableBuild $shell $sleeping $work 350 } 'build exceeded its deadline'
$child = Launch $shell $sleeping $work 350
try {
    Expect-Failure { Complete $child } 'test exceeded its deadline'
} finally { Stop-Child $child }
$child = Launch $shell $sleeping $work 350
try {
    Expect-Failure { Read-Marker $child 'ready' } 'Timed out waiting for ready'
} finally { Stop-Child $child }

# A full stderr pipe must not prevent the child from reaching its stdout marker.
$flood = $flags + '[Console]::Error.Write("e" * 262144); [Console]::WriteLine("ready"); [Console]::WriteLine("done")'
$child = Launch $shell $flood $work 10000
try {
    Read-Marker $child 'ready'
    $actual = Complete $child
    if ($actual.Out -cne "done$lf" -or $actual.Err.Length -ne 262144) { throw 'Lost output while reading markers.' }
} finally { Stop-Child $child }

# The direct child exits successfully. Its descendant still holds the inherited
# stdout/stderr handles; neither WaitForExit alone nor killing the exited PID suffices.
$spawn = @'
$start = [Diagnostics.ProcessStartInfo]::new([Environment]::ProcessPath)
$start.UseShellExecute = $false
$start.CreateNoWindow = $true
$start.RedirectStandardInput = $true
foreach ($arg in '-NoLogo','-NoProfile','-NonInteractive','-Command','[Threading.Thread]::Sleep(15000)') {
    $start.ArgumentList.Add($arg)
}
$leaf = [Diagnostics.Process]::Start($start)
try { [Console]::WriteLine("$($leaf.Id) $($leaf.StartTime.ToFileTimeUtc())") } finally { $leaf.Dispose() }
'@
if ($launchMode -eq 'BeforeExecution') {
    # Hold a real fast-spawning payload at the same enrollment boundary used
    # by Launch. Test cleanup without ever releasing it, as on a failed check.
    $info = [Diagnostics.ProcessStartInfo]::new($shell)
    $info.UseShellExecute = $false
    $info.StartSuspended = $true
    $info.CreateNoWindow = $true
    $info.RedirectStandardOutput = $true
    if ($info.PSObject.Properties['KillOnParentExit']) { $info.KillOnParentExit = $true }
    foreach ($arg in ($flags + $spawn)) { $info.ArgumentList.Add($arg) }
    $job = [WangResumableJob]::new()
    $held = $null
    try {
        $held = $job.Start($info)
        $marker = $held.StandardOutput.ReadLineAsync()
        if (!$job.Contains($held) -or $marker.Wait(250) -or $held.HasExited) {
            throw 'Expected an enrolled, not-yet-executing parent.'
        }
    } finally {
        if ($held) { Stop-Child ([pscustomobject]@{ Job = $job; Process = $held; Stage = 'held launch' }) }
        else { $job.Dispose() }
    }
    if (!$marker.Wait(2000) -or $null -ne $marker.GetAwaiter().GetResult()) {
        throw 'Suspended parent ran a payload before cancellation.'
    }
}
$child = Launch $shell ($flags + $spawn) $work 10000
$observer = $null
try {
    try {
        if ($launchMode -eq 'BeforeExecution' -and !$child.Process.StartInfo.StartSuspended) {
            throw 'Fast-spawning parent was not launched suspended.'
        }
        $line = $child.Process.StandardOutput.ReadLineAsync()
        if (!$line.Wait(10000)) { throw 'Missing owned child identity.' }
        $idText, $timeText = $line.GetAwaiter().GetResult().Split(' ')
        $observer = [Diagnostics.Process]::GetProcessById([int]$idText)
        if ($observer.StartTime.ToFileTimeUtc() -ne [long]$timeText) { throw 'Unexpected process identity.' }
        if (!$child.Process.WaitForExit(5000) -or $child.Process.ExitCode -ne 0) { throw 'Expected successful parent exit.' }
        # Windows can also account for an implicit console host; verify the exact
        # held-pipe process independently, not a platform-specific process count.
        if ($child.Job.Active -lt 1 -or $observer.HasExited -or !$child.Job.Contains($observer)) {
            throw 'Expected the fast-spawned descendant to belong to the same private job.'
        }
        Expect-Failure { Complete $child 200 } 'stream drain exceeded its deadline'
    } finally { Stop-Child $child }
    if (!$observer.WaitForExit(2000)) { throw 'Owned descendant survived the gate.' }
} finally {
    if ($observer) { $observer.Dispose() }
}
"Resumable process checks passed ($launchMode): capabilities, build/run/marker deadlines, stderr backpressure and inherited-pipe descendant cleanup."
