#requires -Version 7.4
# One fresh process per sample. Never use timing data from a wrong result.
param(
    [string]$Wang = "$PSScriptRoot/../../target/release/wang$(if ($IsWindows) {'.exe'})",
    [ValidateRange(3,99)][int]$Runs = 9,
    [string]$OutDir = "$PSScriptRoot/../../build/script-bench/$([guid]::NewGuid().ToString('N'))"
)
$ErrorActionPreference='Stop'
$PSNativeCommandUseErrorActionPreference=$true
[Threading.Thread]::CurrentThread.CurrentCulture=[Globalization.CultureInfo]::InvariantCulture
$Wang=(Resolve-Path $Wang).Path
$out=[IO.Directory]::CreateDirectory($OutDir).FullName
$ext=if ($IsWindows) {'.exe'} else {''}
$rust="$out/task-rust$ext"
$go="$out/task-go$ext"
rustc -O "$PSScriptRoot/task.rs" -o $rust
go build -trimpath -o $go "$PSScriptRoot/task.go"
$node=(Get-Command node -CommandType Application | Select-Object -First 1).Source
$ps=(Get-Process -Id $pid).Path
$envInfo=[ordered]@{
    utc=[datetime]::UtcNow.ToString('o')
    os=[Runtime.InteropServices.RuntimeInformation]::OSDescription
    arch=[Runtime.InteropServices.RuntimeInformation]::ProcessArchitecture.ToString()
    cpu=if ($IsWindows) { (Get-CimInstance Win32_Processor | Select-Object -First 1).Name } elseif ($IsMacOS) { sysctl -n machdep.cpu.brand_string } else { uname -m }
    wang=(& $Wang version); wangSHA256=(Get-FileHash $Wang).Hash
    go=(go version); rust=(rustc -V); node=(& $node --version); pwsh=$PSVersionTable.PSVersion.ToString()
}
if ($IsWindows -and !('ScriptBench.Peak' -as [type])) {
    Add-Type @'
using System;
using System.Runtime.InteropServices;
namespace ScriptBench {
  public static class Peak {
    [DllImport("psapi.dll", SetLastError=true)]
    static extern bool GetProcessMemoryInfo(IntPtr h, [Out] ulong[] counters, int size);
    public static long Bytes(IntPtr h) {
      if (IntPtr.Size != 8) throw new PlatformNotSupportedException();
      var counters = new ulong[10];
      if (!GetProcessMemoryInfo(h, counters, 80)) throw new System.ComponentModel.Win32Exception();
      return (long)counters[1];
    }
  }
}
'@
}
function Sample([string]$Exe, [string[]]$Argv, [string]$Data, [string]$Expected) {
    $p=[Diagnostics.Process]::new()
    $si=$p.StartInfo
    $si.FileName=$Exe
    if ($IsMacOS) {
        $si.FileName='/usr/bin/time'
        $si.ArgumentList.Add('-l')
        $si.ArgumentList.Add($Exe)
    }
    foreach ($arg in $Argv) { $si.ArgumentList.Add($arg) }
    $si.UseShellExecute=$false
    $si.RedirectStandardOutput=$true
    $si.RedirectStandardError=$true
    $si.RedirectStandardInput=$true
    $si.StandardInputEncoding=[Text.UTF8Encoding]::new($false)
    $si.StandardOutputEncoding=[Text.UTF8Encoding]::new($false)
    try {
        $timer=[Diagnostics.Stopwatch]::StartNew()
        [void]$p.Start()
        $handle=$p.Handle
        $read=$p.StandardOutput.ReadToEndAsync()
        $errors=$p.StandardError.ReadToEndAsync()
        $write=$p.StandardInput.WriteAsync($Data)
        if (!$write.Wait(30000)) { throw "stdin timeout: $Exe" }
        $p.StandardInput.Close()
        if (!$p.WaitForExit(60000)) { throw "timeout: $Exe" }
        $timer.Stop()
        $err=$errors.GetAwaiter().GetResult()
        $actual=$read.GetAwaiter().GetResult().ReplaceLineEndings([string][char]10)
        if ($p.ExitCode -or $actual -cne $Expected) { throw "$Exe output mismatch or exit $($p.ExitCode): $err" }
        $peak=$null
        if ($IsWindows) { $peak=[ScriptBench.Peak]::Bytes($handle) }
        elseif ($IsMacOS -and $err -match '(?m)^\s*(\d+)\s+maximum resident set size') { $peak=[long]$Matches[1] }
        if ($null -ne $peak -and $peak -le 0) { throw 'Invalid peak' }
        [pscustomobject]@{ ms=$timer.Elapsed.TotalMilliseconds; peakBytes=$peak }
    } finally {
        if ($p.Id -and !$p.HasExited) { $p.Kill($true) }
        $p.Dispose()
    }
}
$lf=[string][char]10
$data=[Text.StringBuilder]::new()
$want=[Text.StringBuilder]::new()
for ($i=1; $i -le 20000; $i++) {
    $text=if ($i % 10 -eq 0) { "ERR id=$i" } else { "OK id=$i" }
    [void]$data.Append("  $text  $lf")
    if ($i % 10 -eq 0) { [void]$want.Append("$text$lf") }
}
$tasks=[ordered]@{
    start=@{ data=''; expected="42$lf"; wang=@('-e','6 * 7'); ps='6 * 7' }
    compute=@{ data=''; expected="823661264$lf"
        wang=@('-e','var s: int = 1; for i in 0..200000 { s = (s * 31 + i) % 1000000007; } s')
        ps='[long]$s=1; for($i=0;$i -lt 200000;$i++){ $s=($s*31+$i)%1000000007 }; $s' }
    filter=@{ data=$data.ToString(); expected=$want.ToString()
        wang=@('--each','-e','let t = line.Trim(); if (t.StartsWith("ERR ")) { Io.Println(t) }')
        ps='while ($null -ne ($s=[Console]::ReadLine())) { $t=$s.Trim(); if($t.StartsWith("ERR ",[StringComparison]::Ordinal)){[Console]::WriteLine($t)} }' }
}
$rows=[Collections.Generic.List[object]]::new()
foreach ($name in $tasks.Keys) {
    $task=$tasks[$name]
    $commands=@(
        @{label='Wang Script'; exe=$Wang; argv=@('script')+$task.wang}
        @{label='Rust'; exe=$rust; argv=@($name)}
        @{label='Go'; exe=$go; argv=@($name)}
        @{label='TypeScript'; exe=$node; argv=@("$PSScriptRoot/task.ts",$name)}
        @{label='pwsh'; exe=$ps; argv=@('-NoLogo','-NoProfile','-NonInteractive','-Command',$task.ps)}
    )
    for ($r=0; $r -le $Runs; $r++) {
        for ($i=0; $i -lt $commands.Count; $i++) {
            $c=$commands[($i+$r)%$commands.Count]
            $value=Sample $c.exe $c.argv $task.data $task.expected
            if ($r -ne 0) {
                $rows.Add([pscustomobject]@{ task=$name; engine=$c.label; run=$r; ms=$value.ms; peakBytes=$value.peakBytes })
            }
        }
    }
    "$name : $Runs valid runs per engine"
}
[ordered]@{environment=$envInfo; runs=$Runs; samples=$rows} | ConvertTo-Json -Depth 5 | Set-Content "$out/samples.json" -Encoding utf8
& "$PSScriptRoot/chart.ps1" -Samples "$out/samples.json"
"Report: $out"
