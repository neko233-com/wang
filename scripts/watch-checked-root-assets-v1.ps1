# Local-only MSVC/ML64 observation. This does not issue a production receipt.
# Requires PowerShell/.NET suspended ProcessStartInfo and an external review.
[CmdletBinding()]
param(
  [Parameter(Mandatory)][string]$Reviewed,
  [Parameter(Mandatory)][ValidatePattern('^[0-9a-f]{64}$')][string]$ReviewedSHA,
  [Parameter(Mandatory)][switch]$LocalObservation
)
Set-StrictMode -Version Latest
$ErrorActionPreference='Stop'
if(!$LocalObservation){throw 'only scoped local observation is supported'}
$utf=[Text.UTF8Encoding]::new($false,$true)
$Profile='wang-win64-checked-local-observation/1'
$Frame='wang-win64-checked-root-coff-v1'
$Roles=@('entry-fs','chkstk','types','sync','log')
$Name=@{'entry-fs'='entry';types='types';sync='sync';log='log';chkstk='stack'}
$Corpus=[ordered]@{
 'entry-fs'=@('runtime.c','fs_root/kernel.inc','deadline_queue.inc','fs_root/types.inc','fs_root/executor.inc','fs_root/graph.inc','fs_root/turn.inc','fs_root/service.inc','fs_root_authority.inc','fs_root/exit.inc','fs_root/terminal.inc','fs_root/invoke.inc','fs_root/receiver.inc','fs_root/entry.inc','fs_root/deadline.inc','clock_us.h','plugin_windows.inc','fs_root/startup.inc')
 types=@('runtime_types.c','bytes_runtime.inc','compress_runtime.inc','json_parse.inc','ownership_runtime.inc','server_runtime.inc')
 sync=@('sync_runtime.c');log=@('log_runtime.c');chkstk=@('chkstk.asm')
}
$Fixed=@('/nologo','/O2','/Gy','/Gw','/GS-','/Zl','/Brepro','/TC','/DWANG_FREESTANDING','/c')
$Vendor=[ordered]@{
 'cl.exe'='88c8344236a27a6e727e0a8edc49aaa2690bdc7a9464b9d18cc7abe70a9f1c0d';
 'ml64.exe'='a776cf32777d2df2e201a769bb5bd6502bb72bac98f60c6f53a4bfcecd0db8ed';
 'c1.dll'='48bb561939cfd8fbf194bb73b111b2083912da4fb81af2c181cbe8f4b89e5ad1';
 'c2.dll'='98050f97d60f7e95fcaf3525a7103e4818fba498a43563922476819ce88ed162';
 'vctip.exe'='e175c981ca866689bf8f8d9bd5ba1e71e2eb1c9d389de555744b0cb439250996'
}
function Sha([string]$file){(Get-FileHash -LiteralPath $file -Algorithm SHA256).Hash.ToLowerInvariant()}
function Dig([byte[]]$bytes){[Convert]::ToHexString([Security.Cryptography.SHA256]::HashData($bytes)).ToLowerInvariant()}
function Exact($d,[string[]]$keys){
 if($d -isnot [Collections.IDictionary] -or $d.Count -ne $keys.Count){throw 'unsupported structured record shape'}
 foreach($k in $d.Keys){if($k -cnotin $keys){throw 'unreviewed structured field'}}
}
function Canon([string]$file){
 if($file -cnotmatch '^[A-Za-z]:\\' -or [IO.Path]::GetFullPath($file) -ine $file){throw 'noncanonical local path'}
 $n=Get-Item -LiteralPath $file -Force
 if($n.FullName -ine $file){throw 'path mismatch'}
 while($n){
  if($n.Attributes -band [IO.FileAttributes]::ReparsePoint){throw 'unreviewed reparse path'}
  if($n -is [IO.DirectoryInfo]){$n=$n.Parent}else{$n=$n.Directory}
 }
}
function Below([string]$child,[string]$parent){
 $child.StartsWith($parent.TrimEnd('\')+'\',[StringComparison]::OrdinalIgnoreCase)
}
function Nearby([string]$a,[string]$b){($a -ieq $b) -or (Below $a $b) -or (Below $b $a)}
function New-Raw([string]$file,[byte[]]$b){
 $f=[IO.File]::Open($file,[IO.FileMode]::CreateNew,[IO.FileAccess]::Write,[IO.FileShare]::Read)
 try{$f.Write($b,0,$b.Length);$f.Flush($true)}finally{$f.Dispose()}
}
function Json-Out([string]$file,$doc){New-Raw $file ($utf.GetBytes(($doc|ConvertTo-Json -Depth 15)))}
function Read-Raw([string]$p,[int]$max){
 Canon $p
 $file=Get-Item -LiteralPath $p
 if($file -isnot [IO.FileInfo] -or !$file.Length -or $file.Length -gt $max){throw 'unreviewed file bounds'}
 [IO.File]::ReadAllBytes($p)
}
# Reject duplicate JSON fields at every level before converting to a hashtable.
function Json-In([string]$p,[string]$expected){
 $b=Read-Raw $p 1048576
 if((Dig $b) -cne $expected){throw 'reviewed JSON digest mismatch before parse'}
 $text=$utf.GetString($b)
 $raw=[Text.Json.JsonDocument]::Parse($text,[Text.Json.JsonDocumentOptions]::new())
 function Unique($el){
  if($el.ValueKind -eq [Text.Json.JsonValueKind]::Object){
   $s=[Collections.Generic.HashSet[string]]::new([StringComparer]::OrdinalIgnoreCase)
   foreach($each in $el.EnumerateObject()){if(!$s.Add($each.Name)){throw 'duplicate JSON key'};Unique $each.Value}
  }elseif($el.ValueKind -eq [Text.Json.JsonValueKind]::Array){
   foreach($each in $el.EnumerateArray()){Unique $each}
  }
 }
 try{Unique $raw.RootElement; $text|ConvertFrom-Json -AsHashtable -Depth 30}finally{$raw.Dispose()}
}
function Add-Lock([string]$file,[string]$sha){
 Canon $file
 if($sha -cnotmatch '^[0-9a-f]{64}$' -or $sha -ceq ('0'*64)){throw 'unsigned/unreviewed byte pin'}
 if($held.Contains($file)){
  if($held[$file].sha -cne $sha){throw 'conflicting pins for input'}
  return
 }
 $s=[IO.File]::Open($file,[IO.FileMode]::Open,[IO.FileAccess]::Read,[IO.FileShare]::Read)
 try {
   $id=[WangResumableJob]::Identity($s.SafeFileHandle)
   if($id[0] -ine ('\\?\'+$file) -or (Hash-Handle $s) -cne $sha -or (Sha $file) -cne $sha){throw 'actual held input mismatch'}
   $held[$file]=[ordered]@{file=$id;stream=$s;sha=$sha};$s=$null
 }finally{if($s){$s.Dispose()}}
}
function Hash-Handle([IO.FileStream]$f){
 $f.Position=0;[Convert]::ToHexString([Security.Cryptography.SHA256]::HashData($f)).ToLowerInvariant()
}
function Locked {
 foreach($p in $held.Keys){
   $v=$held[$p]
   Canon $p
   if((Sha $p) -cne $v.sha -or (Hash-Handle $v.stream) -cne $v.sha -or
      (([WangResumableJob]::Identity($v.stream.SafeFileHandle))-join '|') -cne ($v.file -join '|')){throw 'held bytes or identities changed'}
 }
}
function Marker([string]$stage,[string]$role){
 $names=$Corpus[$role]
 $h=[Security.Cryptography.IncrementalHash]::CreateHash([Security.Cryptography.HashAlgorithmName]::SHA256)
 function Feed([byte[]]$b){$h.AppendData([BitConverter]::GetBytes([uint64]$b.Length));$h.AppendData($b)}
 try {
   $pre=if($role -ceq 'entry-fs'){'wang_fs_root_input_v1_'}else{'wang_types_input_v1_'}
   if($role -ceq 'entry-fs'){
     Feed ($utf.GetBytes($pre));Feed ($utf.GetBytes(((@($Fixed)+@('/DWANG_FS_ROOT_ENTRY_V1=1','/DWANG_FS_ROOT_INPUT_MARKER=')) -join ' ')))
   }
   foreach($n in $names){Feed ($utf.GetBytes($n));Feed (Read-Raw "$stage\src\$($n.Replace('/','\'))" 8388608)}
   "$pre$([Convert]::ToHexString($h.GetHashAndReset()).ToLowerInvariant())"
 }finally{$h.Dispose()}
}
function Initialize-ResumableJob {
    if ('WangResumableJob' -as [type]) { return }
    # A process can exit while a descendant still owns one of the redirected pipes.
    # Keep a private kernel job for this invocation, not a snapshot of similarly named processes.
    Add-Type -TypeDefinition @'
using System;
using System.ComponentModel;
using System.Diagnostics;
using System.Runtime.InteropServices;
using System.Threading;
using Microsoft.Win32.SafeHandles;

public sealed class WangResumableJob : IDisposable {
    [StructLayout(LayoutKind.Sequential)]
    struct ExtendedLimits {
        public long ProcessTime, JobTime;
        public uint Flags;
        public UIntPtr MinWorkingSet, MaxWorkingSet;
        public uint MaxProcesses;
        public UIntPtr Affinity;
        public uint PriorityClass, SchedulingClass;
        public ulong Reads, Writes, Other, ReadBytes, WrittenBytes, OtherBytes;
        public UIntPtr ProcessMemory, JobMemory, PeakProcessMemory, PeakJobMemory;
    }
    [StructLayout(LayoutKind.Sequential)]
    struct Accounting {
        public long User, Kernel, PeriodUser, PeriodKernel;
        public uint Faults, Processes, Active, Terminated;
    }
    [DllImport("kernel32.dll", SetLastError=true)]
    static extern SafeFileHandle CreateJobObjectW(IntPtr security, IntPtr name);
    [DllImport("kernel32.dll", SetLastError=true)]
    static extern bool SetInformationJobObject(SafeFileHandle job, int cls, ref ExtendedLimits info, int size);
    [DllImport("kernel32.dll", SetLastError=true)]
    static extern bool QueryInformationJobObject(SafeFileHandle job, int cls, out Accounting info, int size, IntPtr returned);
    [DllImport("kernel32.dll", SetLastError=true)]
    static extern bool AssignProcessToJobObject(SafeFileHandle job, SafeProcessHandle process);
    [DllImport("kernel32.dll", SetLastError=true)]
    static extern bool IsProcessInJob(SafeProcessHandle process, SafeFileHandle job, out bool member);
    [DllImport("kernel32.dll", SetLastError=true)]
    static extern bool TerminateJobObject(SafeFileHandle job, uint exitCode);

    [DllImport("kernel32.dll", EntryPoint="QueryInformationJobObject",SetLastError=true)]
    static extern bool Snapshot(SafeFileHandle job,int cls,IntPtr info,int bytes,IntPtr returned);
    public long[] Members() {
        IntPtr data = Marshal.AllocHGlobal(4096);
        try {
            if (!Snapshot(job,3,data,4096,IntPtr.Zero)) throw new Win32Exception();
            int n = Marshal.ReadInt32(data,4);
            if (n < 0 || n > (4096-8)/IntPtr.Size) throw new InvalidOperationException("bad job list");
            var ids = new long[n];
            for (int i=0;i<n;i++) ids[i]=Marshal.ReadIntPtr(data,8+i*IntPtr.Size).ToInt64();
            return ids;
        } finally { Marshal.FreeHGlobal(data); }
    }

    [StructLayout(LayoutKind.Sequential)]
    struct FileRec {
        public uint Attr, CreationLow, CreationHigh, AccessLow, AccessHigh;
        public uint WriteLow, WriteHigh, Volume, SizeHigh, SizeLow, Links, IndexHigh, IndexLow;
    }
    [DllImport("kernel32.dll", SetLastError=true)]
    static extern bool GetFileInformationByHandle(SafeFileHandle h, out FileRec f);
    [DllImport("kernel32.dll", CharSet=CharSet.Unicode, SetLastError=true)]
    static extern uint GetFinalPathNameByHandleW(SafeFileHandle h, System.Text.StringBuilder p, uint size, uint flags);
    [DllImport("kernel32.dll", CharSet=CharSet.Unicode, SetLastError=true)]
    static extern bool QueryFullProcessImageNameW(SafeProcessHandle h, uint flags, System.Text.StringBuilder p, ref uint size);
    public static string[] Identity(SafeFileHandle h) {
        FileRec f;
        var p = new System.Text.StringBuilder(32768);
        uint n = GetFinalPathNameByHandleW(h, p, (uint)p.Capacity, 0);
        if (n == 0 || n >= p.Capacity || !GetFileInformationByHandle(h, out f))
            throw new Win32Exception();
        return new string[]{p.ToString(), f.Volume.ToString("X8")+":"+f.IndexHigh.ToString("X8")+f.IndexLow.ToString("X8"),
            f.Links.ToString(), f.SizeHigh.ToString("X8")+f.SizeLow.ToString("X8"),
            f.WriteHigh.ToString("X8")+f.WriteLow.ToString("X8"), f.Attr.ToString("X8")};
    }
    public static string Image(SafeProcessHandle h) {
        var p = new System.Text.StringBuilder(32768);
        uint n = (uint)p.Capacity;
        if (!QueryFullProcessImageNameW(h, 0, p, ref n)) throw new Win32Exception();
        return p.ToString();
    }
    readonly SafeFileHandle job;
    public WangResumableJob() {
        job = CreateJobObjectW(IntPtr.Zero, IntPtr.Zero);
        if (job.IsInvalid) throw new Win32Exception();
        var limits = new ExtendedLimits { Flags = 0x2000 }; // JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE
        if (!SetInformationJobObject(job, 9, ref limits, Marshal.SizeOf<ExtendedLimits>())) {
            var failure = new Win32Exception();
            job.Dispose();
            throw failure;
        }
    }
    public Process Start(ProcessStartInfo info) {
        var process = Process.Start(info);
        // Bind only the handle returned by Start. Even a managed assignment
        // exception must reap a not-yet-enrolled process before propagating.
        try {
            if (!AssignProcessToJobObject(job, process.SafeHandle)) throw new Win32Exception();
            return process;
        } catch {
            try {
                if (!process.HasExited) process.Kill(true);
                if (!process.WaitForExit(5000)) throw new TimeoutException("Could not stop unassigned test process.");
            } finally { process.Dispose(); }
            throw;
        }
    }
    public bool Contains(Process process) {
        bool member;
        if (!IsProcessInJob(process.SafeHandle, job, out member)) throw new Win32Exception();
        return member;
    }
    public uint Active {
        get {
            Accounting info;
            if (!QueryInformationJobObject(job, 1, out info, Marshal.SizeOf<Accounting>(), IntPtr.Zero))
                throw new Win32Exception();
            return info.Active;
        }
    }
    public void Stop(int milliseconds) {
        if (Active == 0) return;
        if (!TerminateJobObject(job, 1)) throw new Win32Exception();
        var timer = Stopwatch.StartNew();
        while (Active != 0) {
            if (timer.ElapsedMilliseconds >= milliseconds) throw new TimeoutException("Resumable process tree did not exit.");
            Thread.Sleep(10);
        }
    }
    public void Dispose() { job.Dispose(); }
}
'@
}

function Get-ResumableLaunchMode([type]$Info = [Diagnostics.ProcessStartInfo],
                                 [type]$Handle = [Microsoft.Win32.SafeHandles.SafeProcessHandle]) {
    # PowerShell 7.4+ spans multiple .NET releases. Do not turn a partial API or
    # an enrollment/resume failure into an unsupervised second launch.
    $suspend = $Info.GetProperty('StartSuspended')
    $resume = $Handle.GetMethod('Resume', [type[]]@())
    if (!$suspend -and !$resume) { return 'PostStart' }
    if (!$suspend -or !$resume -or !$suspend.CanWrite -or $suspend.PropertyType -ne [bool] -or $resume.IsStatic) {
        throw 'Incomplete suspended-process support; refusing to launch the resumable test.'
    }
    return 'BeforeExecution'
}
if((Get-ResumableLaunchMode) -ne 'BeforeExecution' -or ('WangResumableJob' -as [type])){throw 'untrusted job API'}
Initialize-ResumableJob





function Array-Same($left,$right){
 ($left -is [array]) -and ($right -is [array]) -and
 (($left -join [char]0) -ceq ($right -join [char]0))
}
function No-Extra($dir,$expected){
 Canon $dir
 $items=@(Get-ChildItem -LiteralPath $dir -Force|ForEach-Object {$_.Name}|Sort-Object -CaseSensitive)
 if(($items -join '|') -cne ((@($expected|Sort-Object -CaseSensitive)) -join '|')){throw 'unexpected staging files'}
}
function Recipe-Args([string]$role,[string]$entry,[string]$types){
 $out="raw/$($Name[$role]).obj"
 $f=if($role -ceq 'chkstk'){@('/nologo','/c')}else{@($Fixed)}
 if($role -ceq 'entry-fs'){$f+=@('/DWANG_FS_ROOT_ENTRY_V1=1',"/DWANG_FS_ROOT_INPUT_MARKER=$entry")}
 if($role -ceq 'types'){$f+=@("/DWANG_TYPES_SOURCE_MARKER=$types")}
 if($role -ceq 'sync'){$f+=@('/std:c11','/experimental:c11atomics')}
 @($f)+@("src/$($Corpus[$role][0])","/Fo$out")
}
function Stage-Files([string]$src,[string]$p){
 Canon $p
 foreach($it in Get-ChildItem -LiteralPath $p -Force){
   if($it.Attributes -band [IO.FileAttributes]::ReparsePoint){throw 'unexpected staged alias'}
   if($it -is [IO.DirectoryInfo]){Stage-Files $src $it.FullName}
   elseif($it -is [IO.FileInfo]){$it.FullName.Substring($src.Length+1).Replace('\','/')}
   else{throw 'unapproved staging entry type'}
 }
}
function Read-Stage($s){
 Exact $s @('label','path','plan_sha256')
 if($s.label -cnotin @('a','b')){throw 'not a neutral two-stage label'}
 $d=$s.path
 No-Extra $d @('src','raw','tmp','runner-plan.json')
 No-Extra "$d\raw" @();No-Extra "$d\tmp" @()
 if(!((@((Stage-Files "$d\src" "$d\src")|Sort-Object -CaseSensitive) -join '|') -ceq
      (@($recipe.raw.Keys|Sort-Object -CaseSensitive) -join '|'))){throw 'not the complete neutral raw corpus'}
 foreach($n in $recipe.raw.Keys){Add-Lock "$d\src\$($n.Replace('/','\'))" $recipe.raw[$n]}
 Add-Lock "$d\runner-plan.json" $s.plan_sha256
 $plan=Json-In "$d\runner-plan.json" $s.plan_sha256
 Exact $plan @('format','recipe','source_commit','source_tree','jobs','environment','inherit_environment','expected_system_reads','notes')
 if($plan.format -cne $Frame -or $plan.recipe -cne $authority.recipe_sha256 -or $plan.source_commit -cne $recipe.source_commit -or
 $plan.source_tree -cne $recipe.source_tree -or $plan.inherit_environment -isnot [bool] -or $plan.inherit_environment -or
 $plan.jobs.Count -ne 5){throw 'unreviewed authored plan'}
 $entry=Marker $d 'entry-fs';$types=Marker $d 'types'
 if($entry -cne $authority.markers['entry-fs'] -or $types -cne $authority.markers.types){throw 'raw source marker mismatch'}
 $n=0
 foreach($role in $Roles){
   $tool=if($role -ceq 'chkstk'){$recipe.tools.ml64}else{$recipe.tools.cl}
   $job=$plan.jobs[$n]
   Exact $job @('role','program','tool_sha256','args','cwd','limit_ms')
   if($job.role -cne $role -or $job.program -ine $tool.path -or $job.tool_sha256 -cne $tool.sha256 -or $job.cwd -cne '.' -or
      $job.limit_ms -ne 60000 -or !(Array-Same $job.args (Recipe-Args $role $entry $types))){throw 'unreviewed role or flags'}
   $n++
 }
 $envCheck=[ordered]@{SystemRoot=$recipe.system_root;WINDIR=$recipe.system_root;SystemDrive=([IO.Path]::GetPathRoot($recipe.system_root).TrimEnd('\'));
  PATH=$vc;INCLUDE=(@($recipe.sdk_include_dirs) -join ';');TEMP='tmp';TMP='tmp'}
 Exact $plan.environment @($envCheck.Keys)
 foreach($k in $envCheck.Keys){if($plan.environment[$k] -cne $envCheck[$k]){throw 'closed environment differs from reviewed plan'}}
 # Receipt lists are not observations; they are upper bounds supplied ahead of time.
 Exact $plan.expected_system_reads $Roles
 foreach($role in $Roles){if(!(Array-Same $plan.expected_system_reads[$role] $recipe.system_reads[$role])){throw 'system expected-input contract mismatch'}}
 [ordered]@{label=$s.label;path=$d;plan=$plan;planSHA=$s.plan_sha256;env=$envCheck;entry=$entry;types=$types}
}
function Observe-Dependencies($stage,[string]$role,[string]$path){
 $report=Json-In $path $held[$path].sha
 Exact $report @('Version','Data')
 if($report.Version -cne $authority.ms_sideband_version){throw 'unrecognized MSVC dependency version'}
 $data=$report.Data
 if($data -isnot [Collections.IDictionary] -or !$data.Contains('Source') -or !$data.Contains('Includes')){throw 'missing real dependency sideband'}
 foreach($k in $data.Keys){
  if($k -cnotin @('Source','Includes','PCH','ProvidedModule','ImportedModules','ImportedHeaderUnits')){throw 'unknown MSVC dependency field'}
 }
 foreach($k in @('PCH','ProvidedModule')){
  if($data.Contains($k) -and $null -ne $data[$k] -and ($data[$k] -isnot [string] -or $data[$k])){throw 'unsupported PCH or module sideband'}
 }
 foreach($k in @('ImportedModules','ImportedHeaderUnits')){
  if($data.Contains($k) -and ($data[$k] -isnot [array] -or $data[$k].Count)){throw 'unsupported imported native module'}
 }
 $top="$($stage.path)\src\$($Corpus[$role][0].Replace('/','\'))"
 if($data.Source -ine $top -or $data.Includes -isnot [array]){throw 'sideband did not describe the actual translation unit'}
 $set=[Collections.Generic.HashSet[string]]::new([StringComparer]::OrdinalIgnoreCase)
 foreach($file in $data.Includes){
   if($file -isnot [string]){throw 'bad dependency path type'}
   if(!$set.Add($file) -or !$held.Contains($file)){throw 'dependency outside held whitelist or duplicated'}
   Canon $file
   if((Sha $file) -cne $held[$file].sha){throw 'live dependency byte drift'}
 }
 $local=@($Corpus[$role]|Select-Object -Skip 1|ForEach-Object {"$($stage.path)\src\$($_.Replace('/','\'))"})
 $reviewed=@($local)+@($authority.system_includes[$role])
 if(!$set.SetEquals([string[]]$reviewed)){throw 'actual included source or SDK set differs'}
 # Only identity/count/hash in the local summary, not actual path names.
 [ordered]@{kind='MSVC reported include closure';complete_file_opens=$false;local=$local.Count;system=$authority.system_includes[$role].Count;privateSidebandSHA=(Sha $path)}
}
function Modules($p,$job,$ev){
 if($p.HasExited -or !$job.Contains($p)){return}
 try{$all=@($p.Modules)}catch{$ev.unavailableModuleSamples+=1;return}
 if(!$job.Contains($p)){$ev.unavailableModuleSamples+=1;return}
 foreach($m in $all){
   $path=$m.FileName
   if(!$modulePaths.Contains($path)){$ev.unreviewedModuleSamples+=1;continue}
   Canon $path
   if((Sha $path) -cne $modulePaths[$path]){throw 'observed named tool module changed'}
   $ev.modules[$m.ModuleName]=$modulePaths[$path]
 }
 $ev.successfulModuleSamples+=1
}
function Owned-Aux($root,$job,$ev){
 $active=@($job.Members())
 if($active.Count -ne 1 -or $active[0] -eq $root.Id){throw 'unexpected surviving Job member'}
 $aux=[Diagnostics.Process]::GetProcessById([int]$active[0])
 try{
   if(!$job.Contains($aux)){throw 'survivor was not an owned process'}
   $path=[WangResumableJob]::Image($aux.SafeHandle)
   $tip=$recipe.tool_support['vctip.exe']
   $same=@($job.Members())
   if($path -ine $tip.path -or $aux.StartTime.ToUniversalTime().Ticks -lt $ev.startTicks -or
       !$job.Contains($aux) -or (Sha $path) -cne $tip.sha256 -or $same.Count -ne 1 -or $same[0] -ne $aux.Id){
     throw 'unproven surviving auxiliary'
   }
   $ev.aux=[ordered]@{role='vctip.exe';pid=$aux.Id;sha=$tip.sha256;owned=$true;afterRootExitAndEOF=$true}
   if($job.Active){$ev.forcedOwnedAux=$true;$job.Stop(5000)}
 }finally{$aux.Dispose()}
}
function Observe-Job($stage,$base,$dir){
 Locked
 $role=$base.role
 $tool=$base.program
 $args2=@($base.args)
 $deps="raw/$($Name[$role]).includes.json"
 if($role -cne 'chkstk'){$args2+=@('/sourceDependencies',$deps)}
 $psi=[Diagnostics.ProcessStartInfo]::new($tool)
 $psi.UseShellExecute=$false;$psi.CreateNoWindow=$true;$psi.StartSuspended=$true
 if($psi.PSObject.Properties['KillOnParentExit']){$psi.KillOnParentExit=$true}
 $psi.RedirectStandardOutput=$true;$psi.RedirectStandardError=$true;$psi.WorkingDirectory=$stage.path
 foreach($a in $args2){$psi.ArgumentList.Add($a)}
 $psi.Environment.Clear()
 foreach($k in $stage.env.Keys){$psi.Environment[$k]=$stage.env[$k]}
 foreach($k in @('TMP','TEMP')){$psi.Environment[$k]="$($stage.path)\tmp"}
 $raw="$($stage.path)\raw\$($Name[$role]).obj"
 if((Test-Path -LiteralPath $raw) -or (Test-Path -LiteralPath "$($stage.path)\$deps")){throw 'preexisting native output'}
 $ev=[ordered]@{stage=$stage.label;role=$role;toolSHA=$base.tool_sha256;mode='BeforeExecution';argv=$args2;budgetMs=60000;startedUtc=[DateTime]::UtcNow.ToString('O');exit=$null;pid=$null;natural=$false;outEof=$false;errEof=$false;active=$null;forcedOwnedAux=$false;forcedFailureCleanup=$false;aux=$null;error=$null;modules=[ordered]@{};moduleCompleteness='bounded own-root samples only';unreviewedModuleSamples=0;unavailableModuleSamples=0;successfulModuleSamples=0}
 $stampFile="$dir\$role"
 Json-Out "$stampFile.start.json" $ev
 $job=[WangResumableJob]::new();$p=$null;$copy=@();$ev.phase='admission'
 $clock=[Diagnostics.Stopwatch]::StartNew()
 $o=[IO.MemoryStream]::new();$e=[IO.MemoryStream]::new()
 try {
   if($job.Active){throw 'not a new Job'}
   $p=$job.Start($psi)
   $ev.pid=$p.Id;$ev.startTicks=$p.StartTime.ToUniversalTime().Ticks
   $ev.members=@($job.Members())
   if($ev.members.Count -ne 1 -or $ev.members[0] -ne $p.Id -or !$job.Contains($p) -or $job.Active -ne 1 -or
     ([WangResumableJob]::Image($p.SafeHandle)) -ine $tool -or (Sha $tool) -cne $base.tool_sha256){throw 'suspended compiler child provenance'}
   $copy=[Threading.Tasks.Task[]]@($p.StandardOutput.BaseStream.CopyToAsync($o),$p.StandardError.BaseStream.CopyToAsync($e))
   Json-Out "$stampFile.admitted.json" $ev
   if($clock.ElapsedMilliseconds -ge 60000){throw 'before-execution budget exceeded'}
   $p.SafeHandle.Resume();$ev.phase='execution'
   $seen=0
   while(!$p.WaitForExit(25)){
     if($clock.ElapsedMilliseconds -ge 60000){throw 'compiler execution deadline'}
     if($seen -lt 16){Modules $p $job $ev;$seen++}
   }
   $ev.exit=$p.ExitCode;$ev.exitMs=$clock.ElapsedMilliseconds
   if($ev.exitMs -gt 60000 -or ![Threading.Tasks.Task]::WaitAll($copy,5000)){throw 'deadline or missing tool EOF'}
   $ev.outEof=$copy[0].IsCompletedSuccessfully;$ev.errEof=$copy[1].IsCompletedSuccessfully
   if($ev.exit -ne 0 -or !$ev.outEof -or !$ev.errEof){throw 'tool or pipe failure'}
   $wait=[Diagnostics.Stopwatch]::StartNew()
   while($job.Active -and $wait.ElapsedMilliseconds -lt 2000){Start-Sleep -Milliseconds 20}
   if($job.Active){
     if($role -ceq 'chkstk'){throw 'unexpected assembler descendant'}
     Owned-Aux $p $job $ev
   }
   if($job.Active){throw 'owned compiler Job not empty'}
   $ev.natural=!$ev.forcedOwnedAux
   $ev.phase='output-observation'
   $b=Read-Raw $raw 8388608
   if($b.Length -lt 20 -or [BitConverter]::ToUInt16($b,0) -ne 0x8664 -or [BitConverter]::ToUInt16($b,16)){throw 'not a standard AMD64 object observation'}
   Add-Lock $raw (Dig $b)
   $ev.rawSHA=Dig $b
   if($role -ceq 'chkstk'){
     $ev.dependencies=[ordered]@{kind='standalone checked assembler source, no sideband';complete_file_opens=$false}
   }else{
     $side="$($stage.path)\$($deps.Replace('/','\'))"
     Canon $side
   Add-Lock $side (Sha $side)
     $ev.dependencies=Observe-Dependencies $stage $role $side
   }
   Locked;$ev.phase='observed'
 }catch{
   $ev.error=$_.Exception.GetType().Name
   New-Raw "$stampFile.private-error.txt" ($utf.GetBytes($_.Exception.Message))
 }
 finally{
   try {
     if($job.Active){$ev.forcedFailureCleanup=$true;try{$job.Stop(5000)}catch{$ev.cleanupFailed=$true}}
     if($p){$ev.waited=$p.WaitForExit(5000);if($ev.waited){$ev.exit=$p.ExitCode}}
     if($copy.Count -eq 2){
       try{[void][Threading.Tasks.Task]::WaitAll($copy,5000)}catch{if(!$ev.error){$ev.error='stream collection failed'}}
       $ev.outEof=$copy[0].IsCompletedSuccessfully;$ev.errEof=$copy[1].IsCompletedSuccessfully
     }
     $ev.active=$job.Active;$ev.totalMs=$clock.ElapsedMilliseconds
     # Never write tool strings into the observation/receipt: paths may be
     # private and the sideband already stays under the isolated stage.
     New-Raw "$stampFile.private-stdout" ($o.ToArray());New-Raw "$stampFile.private-stderr" ($e.ToArray())
     $ev.stdoutSHA=Dig ($o.ToArray());$ev.stderrSHA=Dig ($e.ToArray())
     $ev.stdoutBytes=$o.Length;$ev.stderrBytes=$e.Length
     Json-Out "$stampFile.observed.json" $ev
   }finally{$job.Dispose();if($p){$p.Dispose()};$o.Dispose();$e.Dispose()}
 }
 if($ev.error -or $ev.exit -ne 0 -or !$ev.outEof -or !$ev.errEof -or $ev.active -ne 0 -or $ev.forcedFailureCleanup){throw "first observed failure in stage $($stage.label) role $role"}
 $ev
}

Canon $Reviewed
if((Sha $Reviewed) -cne $ReviewedSHA){throw 'review authority bytes differ'}
$authority=Json-In $Reviewed $ReviewedSHA
Exact $authority @('format','mode','runner_sha256','recipe','recipe_sha256','evidence_dir','scratch_scope','markers','ms_sideband_version','stages','system_includes')
if($authority.format -cne $Profile -or $authority.mode -cne 'local-observation-only' -or
   (Sha $Reviewed) -cne $ReviewedSHA -or (Sha $PSCommandPath) -cne $authority.runner_sha256 -or
   $authority.ms_sideband_version -cne '1.2' -or $authority.stages -isnot [array] -or $authority.stages.Count -ne 2){
 throw 'independent authority does not cover this local runner'
}
Canon $authority.recipe
if((Sha $authority.recipe) -cne $authority.recipe_sha256){throw 'reviewed recipe bytes differ'}
$recipe=Json-In $authority.recipe $authority.recipe_sha256
if((Sha $authority.recipe) -cne $authority.recipe_sha256 -or $recipe.format -cne $Frame -or
   $recipe.source_commit -cnotmatch '^[0-9a-f]{40}$' -or $recipe.source_tree -cnotmatch '^[0-9a-f]{40}$'){
 throw 'unreviewed ordered source recipe'
}
Exact $recipe @('format','source_commit','source_tree','raw','tools','tool_support','system_inputs','sdk_include_dirs','system_reads','producer_sources','system_root')
Exact $recipe.tools @('cl','ml64')
Exact $recipe.tool_support @('c1.dll','c2.dll','vctip.exe')
$vc=[IO.Path]::GetDirectoryName($recipe.tools.cl.path)
Canon $vc
if($vc -notmatch '\\Hostx64\\x64$' -or $recipe.tools.cl.path -ine "$vc\cl.exe" -or
   $recipe.tools.ml64.path -ine "$vc\ml64.exe" -or $recipe.system_root -ine $env:SystemRoot){
 throw 'not the approved x64 Windows tool directory'
}
Canon $recipe.system_root
Exact $recipe.raw @($Corpus.Values|ForEach-Object {$_})
Exact $recipe.system_reads $Roles
Exact $authority.system_includes $Roles
Exact $authority.markers @('entry-fs','types')
if($authority.markers['entry-fs'] -cnotmatch '^wang_fs_root_input_v1_[0-9a-f]{64}$' -or
   $authority.markers.types -cnotmatch '^wang_types_input_v1_[0-9a-f]{64}$'){
 throw 'both markers require the reviewed exact raw input'
}
if($recipe.sdk_include_dirs -isnot [array] -or $recipe.sdk_include_dirs.Count -lt 1 -or
   $recipe.sdk_include_dirs.Count -gt 16 -or $recipe.system_inputs.Count -gt 1024){throw 'unreviewed SDK bounds'}

$toolsets=[IO.Path]::GetDirectoryName([IO.Path]::GetDirectoryName([IO.Path]::GetDirectoryName($vc)))
$msvcInclude="$toolsets\include"
$kitsBase=[Environment]::GetEnvironmentVariable('ProgramFiles(x86)')
if(!$kitsBase){throw 'Windows Kits install base absent'}
$kitsInclude="$kitsBase\Windows Kits\10\Include"
foreach($root in $recipe.sdk_include_dirs){
 Canon $root
 if($root -ine $msvcInclude -and !(Below $root $msvcInclude) -and !(Below $root $kitsInclude)){
   throw 'not an approved installed MSVC/SDK include root'
 }
}
$held=[ordered]@{};$modulePaths=[ordered]@{};$receipts=@();$bank=$authority.evidence_dir
$a0=$authority.stages[0];$b0=$authority.stages[1]
$ownerRoot=$authority.scratch_scope
Canon $ownerRoot
if([IO.Path]::GetDirectoryName($a0.path) -ine $ownerRoot -or [IO.Path]::GetDirectoryName($b0.path) -ine $ownerRoot -or
   [IO.Path]::GetDirectoryName($bank) -ine $ownerRoot -or $a0.label -cne 'a' -or $b0.label -cne 'b' -or (Nearby $a0.path $b0.path) -or
   $a0.path.Length -eq $b0.path.Length -or (Nearby $a0.path $bank) -or (Nearby $b0.path $bank) -or
   [IO.Path]::GetFullPath($bank) -ine $bank -or (Test-Path -LiteralPath $bank)){
 throw 'two disjoint neutral source layouts and an unused observation bank required'
}
try{
 Add-Lock $Reviewed $ReviewedSHA
 Add-Lock $PSCommandPath $authority.runner_sha256
 Add-Lock $authority.recipe $authority.recipe_sha256
 foreach($k in @('cl','ml64')){
   $t=$recipe.tools[$k];Exact $t @('path','sha256')
   $pin=$Vendor["$k.exe"]
   if($t.sha256 -cne $pin){throw 'unknown compiler/assembler profile'}
   Add-Lock $t.path $pin;$modulePaths[$t.path]=$pin
 }
 foreach($k in $recipe.tool_support.Keys){
   $t=$recipe.tool_support[$k];Exact $t @('path','sha256')
   if($t.path -ine "$vc\$k" -or $t.sha256 -cne $Vendor[$k]){throw 'unknown tool support module'}
   Add-Lock $t.path $t.sha256;$modulePaths[$t.path]=$t.sha256
 }
 foreach($f in $recipe.system_inputs.Keys){
   $knownSdk=$false
   foreach($r in $recipe.sdk_include_dirs){if(Below $f $r){$knownSdk=$true;break}}
   if(!$knownSdk -and !(Below $f $vc)){throw 'system input outside explicitly reviewed tools/SDK roots'}
   Add-Lock $f $recipe.system_inputs[$f]
   if([IO.Path]::GetExtension($f) -in @('.dll','.exe')){$modulePaths[$f]=$recipe.system_inputs[$f]}
 }
 foreach($k in $Roles){
   $reads=$recipe.system_reads[$k];$includes=$authority.system_includes[$k]
   if($reads -isnot [array] -or $includes -isnot [array] -or ($k -ceq 'chkstk' -and $includes.Count)){
     throw 'unexpected stage read/assembler include contract'
   }
   $data=[Collections.Generic.HashSet[string]]::new([StringComparer]::OrdinalIgnoreCase)
   foreach($f in $includes){
     $isSdk=$false
     foreach($r in $recipe.sdk_include_dirs){if(Below $f $r){$isSdk=$true;break}}
     if(!$isSdk -or !$data.Add($f) -or !$held.Contains($f) -or $reads -inotcontains $f){
       throw 'MSVC include not independently pinned'
     }
   }
 }
 $a=Read-Stage $a0;$b=Read-Stage $b0
 foreach($s in @($a,$b)){
  $asm=$utf.GetString((Read-Raw "$($s.path)\src\chkstk.asm" 65536))
  if($asm -match '(?im)^\s*(?:include(?:lib)?|extern(?:def)?|option\s+dllimport)\b'){
     throw 'assembler not a standalone reviewable source'
  }
 }
 Locked
 Canon ([IO.Path]::GetDirectoryName($bank))
 [void](New-Item -ItemType Directory -Path $bank)
 Canon $bank
 Json-Out "$bank\observation-plan.json" ([ordered]@{profile=$Profile;localOnly=$true;recipeSHA=$authority.recipe_sha256;
    planA=$a.planSHA;planB=$b.planSHA;authoritySHA=$ReviewedSHA;actualIncludeProof=$false;allToolReadsProved=$false;artifactCollectionAllowed=$false})
 foreach($stage in @($a,$b)){
   $outdir="$bank\$($stage.label)"
   [void](New-Item -ItemType Directory -Path $outdir);Canon $outdir
   foreach($base in $stage.plan.jobs){$receipts+=@(Observe-Job $stage $base $outdir)}
   No-Extra "$($stage.path)\raw" @('entry.obj','stack.obj','types.obj','sync.obj','log.obj','entry.includes.json','types.includes.json','sync.includes.json','log.includes.json')
   No-Extra "$($stage.path)\tmp" @()
 }
 Locked
 if($receipts.Count -ne 10 -or $receipts[0].startedUtc -ceq $receipts[5].startedUtc){throw 'two independent observation rounds absent'}
 $summary=@(foreach($r in $receipts){
   [ordered]@{stage=$r.stage;role=$r.role;rawSHA=$r.rawSHA;pid=$r.pid;dependencies=$r.dependencies.kind;
     verifiedModuleCount=$r.modules.Count;moduleCompleteness=$r.moduleCompleteness;natural=$r.natural;finalActive=$r.active}
 })
 Json-Out "$bank\local-observation-only.json" ([ordered]@{profile=$Profile;localOnly=$true;roles=$summary;releaseEligible=$false;
    allToolReadsProved=$false;compilerTrustManifestIssued=$false;artifactCollectionAllowed=$false})
 Write-Host 'Local observation complete; no authority for packaging, provisioning, or release.'
}finally{
 foreach($v in $held.Values){$v.stream.Dispose()}
}
