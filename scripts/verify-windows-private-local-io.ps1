#requires -Version 7.4
$ErrorActionPreference = 'Stop'
$PSNativeCommandUseErrorActionPreference = $true
if (!$IsWindows -or [Runtime.InteropServices.RuntimeInformation]::ProcessArchitecture -ne 'X64') {
    throw 'The private local IOCP test requires Windows x64.'
}
$root = (Resolve-Path -LiteralPath "$PSScriptRoot/..").Path
$toolScript = Join-Path $root 'scripts/verify-main.ps1'
$tokens = $null; $errors = $null
$syntax = [Management.Automation.Language.Parser]::ParseFile($toolScript, [ref]$tokens, [ref]$errors)
if ($errors) { throw 'Cannot parse local MSVC setup.' }
$setup = $syntax.Find({
    param($node)
    $node -is [Management.Automation.Language.FunctionDefinitionAst] -and $node.Name -eq 'Initialize-LocalTools'
}, $true)
if (!$setup) { throw 'Cannot find local MSVC setup.' }
. ([ScriptBlock]::Create($setup.Extent.Text))
Initialize-LocalTools
Push-Location -LiteralPath $root
try {
    $base = [IO.Directory]::CreateDirectory((Join-Path $root 'build/local-io-proof')).FullName
    $normal = Join-Path $root 'crates/wang-aot/assets/runtime-fs-x64-windows.obj'
    $normalBefore = (Get-FileHash -LiteralPath $normal -Algorithm SHA256).Hash
    pwsh -NoProfile -File scripts/build-aot-runtime.ps1
    if ((Get-FileHash -LiteralPath $normal -Algorithm SHA256).Hash -ne $normalBefore) {
        throw 'The private probe changed the default runtime COFF.'
    }
    $fixture = Join-Path $root 'crates/wang-aot/tests/fixtures/private_local_io_runtime.c'
    $asm = Join-Path $root 'crates/wang-aot/src/chkstk.asm'
    $obj = Join-Path $base 'private_local_io_runtime.obj'
    $stack = Join-Path $base 'private_local_io_chkstk.obj'
    cl.exe /nologo /O2 /Gy /Gw /GS- /Zl /Brepro /std:c11 /TC /c $fixture "/Fo$obj"
    ml64.exe /nologo /c "/Fo$stack" $asm
    cargo test -p wang-core --lib private_local_io_completes --offline -- --nocapture
    cargo test -p wang-aot --lib self_link_private_local_io_probe --offline -- --ignored --nocapture
    $d=[IO.Directory]::CreateDirectory((Join-Path $base ('native-' + [guid]::NewGuid().ToString('N')))).FullName
    $si=[Diagnostics.ProcessStartInfo]::new((Join-Path $base 'private_local_io_runtime.exe'))
    $si.WorkingDirectory=$d; $si.UseShellExecute=$false; $si.CreateNoWindow=$true
    $si.RedirectStandardOutput=$true; $si.RedirectStandardError=$true
    $p=[Diagnostics.Process]::Start($si)
    function Mark($wanted) {
        $line=$p.StandardOutput.ReadLineAsync()
        if(!$line.Wait(5000)) { throw "timed out waiting for private I/O marker $wanted" }
        if($line.Result -cne $wanted) {
            $detail=if($p.HasExited){"exit=$($p.ExitCode), stderr=$($p.StandardError.ReadToEnd())"}else{"running"}
            throw "expected $wanted / got $($line.Result): $detail"
        }
    }
    function Inventory($count) {
        $deadline=[Diagnostics.Stopwatch]::StartNew()
        do {
            $p.Refresh()
            $list=@($p.Threads | ForEach-Object Id | Sort-Object)
            if($list.Count -eq $count) { return $list }
            Start-Sleep -Milliseconds 1
        } while ($deadline.Elapsed.TotalSeconds -lt 5)
        throw "expected $count OS threads, saw $($list.Count)"
    }
    function Gate($name) { [IO.File]::WriteAllText((Join-Path $d $name),'') }
    try {
        Mark '400'; $p.Refresh(); $before=@($p.Threads | ForEach-Object Id | Sort-Object); if(!$before.Count){throw 'no warmed idle threads'}; Gate 'begin'
        Mark '401'; $held=@(Inventory ($before.Count + 1)); Gate 'release'
        Mark '402'; $after=@(Inventory $before.Count); Gate 'restart'
        Mark '403';
        if(!$p.WaitForExit(5000) -or $p.ExitCode -ne 0 -or $p.StandardError.ReadToEnd() -ne '' -or $p.StandardOutput.ReadToEnd() -ne ''){throw 'invalid private I/O completion'}
        if ((Compare-Object $before $after) -or (Compare-Object $before $held | Where-Object SideIndicator -eq '<=')) {throw 'warmed thread identities did not survive'}
        "self-linked private PE exact 400/401/402/403, warmed OS threads $($before.Count)→$($held.Count)→$($after.Count), restored process handle count."
    } finally {
        if(!$p.HasExited){$p.Kill($true)}
        $p.Dispose()
    }
} finally { Pop-Location }
