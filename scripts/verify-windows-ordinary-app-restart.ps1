#Requires -Version 7.7
# Prepared unsigned App restart only. No Cargo, compiler, or installer.
[CmdletBinding(PositionalBinding=$false)]
param(
    [Parameter(Mandatory)][string]$Plan,
    [Parameter(Mandatory)][ValidatePattern('\A[0-9A-F]{64}\z')][string]$PlanSha256,
    [Parameter(Mandatory)][string]$ScratchRoot,
    [switch]$VerifyPreparedOnly
)
Set-StrictMode -Version Latest
$ErrorActionPreference='Stop'
if (!$IsWindows -or [Runtime.InteropServices.RuntimeInformation]::ProcessArchitecture -ne 'X64') {
    throw 'Restart assay requires Win64.'
}
$lf=[string][char]10
$utf8=[Text.UTF8Encoding]::new($false,$true)
$helperRoot=$PSScriptRoot
$holds=[Collections.Generic.List[object]]::new()
$usedHelpers=[ordered]@{}
$helpers=[ordered]@{
    'verify-windows-ordinary-app-c.ps1'=@{ lf='7CA38480B3923E7633297E34E9BA51E459A9A5F27A44B9E56CFEBEEED0088E01'; crlf='7DF0102C87A6D3532E99D27F651F299F4711A612580BA43C7584FD60A63BF487' }
    'lib/windows-job-evidence.psm1'=@{ lf='7B79B0ABA684E271B05DD8D648237EF6D66B5F643773E3B87BC5BAC8309A930D'; crlf='EEC78F2F972E6B083085FFC7F017DC03062796090E1254235C227BA6E3098418' }
    'verify-windows-focused-matrix.ps1'=@{ lf='13D43279741CDCF4BF21191BDE7239ECB6E57E7A1A6FA1F5A50A4EFD10683023'; crlf='F64BECC6D167FF74FDEF6045AE63921CA2491814046EC032052C7493AABCBC8F' }
    'verify-windows-resumable-tasks.ps1'=@{ lf='921F626310CAA5380C6B36B55BC6FE56C95497C5162FAB5F6EBBC7947D26ED9A'; crlf='691BA29C7E512C24E0D8C3D2412A802C12C0FA07776E9ECB0B3D3EC846E8C559' }
}
# The sole bootstrap: read the independently pinned reviewed script, but
# never execute its entry point. It supplies the original held helpers.
$case=$null; $attempted=$false; $settled=$false; $scratch=$null
$aRecord=$null; $bRecord=$null
try {
    $name='verify-windows-ordinary-app-c.ps1'
    $helperStream=[IO.File]::Open((Join-Path $PSScriptRoot $name),[IO.FileMode]::Open,[IO.FileAccess]::Read,[IO.FileShare]::Read)
    $holds.Add($helperStream)
    if ($helperStream.Length -lt 1 -or $helperStream.Length -gt 65536) { throw 'Wrong reviewed App helper bytes.' }
    [byte[]]$raw=[byte[]]::new([int]$helperStream.Length)
    $helperStream.ReadExactly($raw,0,$raw.Length)
    $digest=[Convert]::ToHexString([Security.Cryptography.SHA256]::HashData($raw))
    if ($digest -cnotin @($helpers[$name].lf,$helpers[$name].crlf)) { throw 'Wrong reviewed App helper digest.' }
    $sourceText=$utf8.GetString($raw)
    $tokens=$null; $syntax=$null
    $ast=[Management.Automation.Language.Parser]::ParseInput($sourceText,[ref]$tokens,[ref]$syntax)
    if (@($syntax).Count) { throw 'Invalid reviewed App helper syntax.' }
    $usedHelpers[$name]=[ordered]@{ raw_sha256=$digest; raw_length=$raw.Length }
    foreach ($function in @('Read-Helper','Read-Definitions','Hold','Confirm-PreparedSdk','Start-OrdinaryApp')) {
        $definition=@($ast.EndBlock.Statements | Where-Object {
            $_ -is [Management.Automation.Language.FunctionDefinitionAst] -and $_.Name -ceq $function
        })
        if ($definition.Count -ne 1) { throw "Missing reviewed helper definition: $function" }
        . ([scriptblock]::Create($definition[0].Extent.Text))
    }
    $reader=Read-Helper 'lib/windows-job-evidence.psm1'
    New-Module -Name WangOrdinaryRestartEvidence -ScriptBlock ([scriptblock]::Create($reader.Text)) | Import-Module -Force
    foreach ($definition in (Read-Definitions 'verify-windows-resumable-tasks.ps1' @(
        'Initialize-ResumableJob','Get-ResumableLaunchMode','Stop-Child','Remaining-Ms','Complete'))) { . $definition }
    foreach ($definition in (Read-Definitions 'verify-windows-focused-matrix.ps1' @(
        'Need','ExactKeys','ReadHeldJson','PlainDirectory','Initialize-FocusedScratch',
        'Complete-FocusedScratch'))) { . $definition }
    Need ((Get-ResumableLaunchMode) -ceq 'BeforeExecution' -and
        !('WangResumableJob' -as [type]) -and !('WangEvidencePipe' -as [type]) -and
        !('WangRestartRecord' -as [type])) 'Clean before-execution Job support is required.'
    PlainDirectory $ScratchRoot

    $spec=ReadHeldJson (Hold $Plan $PlanSha256 8192 -ReadBytes)
    ExactKeys $spec @('schema','source','tree','producer','inputs') 'restart assay plan'
    Need ($spec.schema -is [string] -and $spec.schema -ceq 'wang-ordinary-app-restart-assay/1' -and
        $spec.source -is [string] -and $spec.source -cmatch '\A[0-9a-f]{40}\z' -and
        $spec.tree -is [string] -and $spec.tree -cmatch '\A[0-9a-f]{40}\z') 'Wrong source-bound restart plan.'
    ExactKeys $spec.producer @('path','sha256') 'independent build/producer binding'
    Need ($spec.producer.path -is [string] -and $spec.producer.sha256 -is [string] -and
        $spec.producer.sha256 -cmatch '\A[0-9A-F]{64}\z') 'Invalid producer binding pin.'
    $proof=Hold $spec.producer.path $spec.producer.sha256 8192 -ReadBytes
    $binding=ReadHeldJson $proof
    ExactKeys $binding @('schema','source','tree','target','purpose','roles') 'producer binding'
    foreach ($key in @('schema','source','tree','target','purpose')) {
        Need ($binding[$key] -is [string]) 'Producer identity fields must be scalar.'
    }
    Need ($binding.schema -ceq 'wang-ordinary-app-restart-producer-binding/1' -and
        $binding.source -ceq $spec.source -and $binding.tree -ceq $spec.tree -and
        $binding.target -ceq 'x86_64-pc-windows-msvc' -and
        $binding.purpose -ceq 'ordinary-unsigned-explicit-app-restore') 'Wrong independent build/producer identity.'
    $fixture='crates/wang-embed/tests/fixtures'
    $roles=[ordered]@{
        consumer=@('ordinary-app-restart.exe',1MB,'msvc-embed-import-consumer-pe','')
        embed=@('wang_embed.dll',64MB,'ordinary-embed-abi1-dll','')
        import=@('wang_embed.dll.lib',2MB,'same-source-embed-import-library','')
        header=@('wang_embed.h',128KB,'same-source-embed-header','examples/embed/wang_embed.h')
        sdk_manifest=@('manifest.json',8192,'same-source-embed-sdk-package-manifest','')
        compiler=@('cl.exe',16MB,'pinned-x64-msvc-compiler','')
        producer_exe=@('',64MB,'same-source-app-restart-producer-test-exe','')
        first=@('restart-a.wanglib',4096,'ordinary-app-restart-a','')
        second=@('restart-b.wanglib',4096,'ordinary-app-restart-b','')
        c_source=@('ordinary_app_restart.c',8192,'authored-c-restart-consumer',"$fixture/ordinary_app_restart.c")
        a_source=@('ordinary_app_restart_a.wang',1024,'authored-app-restart-a',"$fixture/ordinary_app_restart_a.wang")
        b_source=@('ordinary_app_restart_b.wang',1024,'authored-app-restart-b',"$fixture/ordinary_app_restart_b.wang")
    }
    ExactKeys $spec.inputs @($roles.Keys) 'restart input roster'
    ExactKeys $binding.roles @($roles.Keys) 'same-source producer role roster'
    $root=[IO.Path]::GetDirectoryName($PSScriptRoot)
    $files=[ordered]@{}
    $unique=[Collections.Generic.HashSet[string]]::new([StringComparer]::OrdinalIgnoreCase)
    Need ($unique.Add($Plan) -and $unique.Add($proof.Path)) 'Plan and producer binding must differ.'
    foreach ($role in $roles.Keys) {
        $pin=$spec.inputs[$role]
        $bound=$binding.roles[$role]
        ExactKeys $pin @('path','sha256') "requested $role"
        ExactKeys $bound @('kind','sha256') "independently approved $role"
        Need ($pin.path -is [string] -and $pin.sha256 -is [string] -and $pin.sha256 -cmatch '\A[0-9A-F]{64}\z' -and
            $unique.Add($pin.path) -and $bound.kind -is [string] -and $bound.kind -ceq $roles[$role][2] -and
            $bound.sha256 -is [string] -and $bound.sha256 -ceq $pin.sha256) "Unbound restart role: $role"
        $leaf=[IO.Path]::GetFileName($pin.path)
        if ($role -ceq 'producer_exe') {
            Need ($leaf -cmatch '\Aordinary_app_producer-[0-9a-f]{16}\.exe\z') 'Wrong exact producer executable role.'
        } else { Need ($leaf -ceq $roles[$role][0]) "Wrong restart role filename: $role" }
        if ($roles[$role][3]) {
            Need ($pin.path -ceq [IO.Path]::GetFullPath((Join-Path $root $roles[$role][3]))) "Wrong authored role path: $role"
        }
        $read=$role -cin @('sdk_manifest','first','second','a_source','b_source')
        $files[$role]=Hold $pin.path $pin.sha256 $roles[$role][1] -ReadBytes:$read
    }
    $bin=[IO.Path]::GetDirectoryName($files.consumer.Path)
    $children=@([IO.Directory]::EnumerateFileSystemEntries($bin) | Select-Object -First 3)
    Need ($files.embed.Path -ceq (Join-Path $bin 'wang_embed.dll') -and $children.Count -eq 2 -and
        $children -ccontains $files.consumer.Path -and $children -ccontains $files.embed.Path) 'Require isolated matching sibling PE/DLL.'
    Confirm-PreparedSdk $files $spec.source

    function Confirm-RestartArchive($Archive,$Authored,[string]$Version) {
        [byte[]]$bytes=$Archive.Bytes
        Need ($bytes.Length -gt 8 -and [Convert]::ToHexString($bytes[0..7]) -ceq '57414E474C494201') 'Not ordinary WANGLIB.'
        $json=ReadHeldJson ([pscustomobject]@{Bytes=[byte[]]$bytes[8..($bytes.Length-1)]})
        ExactKeys $json @('format','abi','name','version','package_version','entry','target','files','links','required','policy') 'App header'
        Need ($json.format -is [string] -and $json.format -ceq 'wanglib/1' -and ($json.abi -is [int] -or $json.abi -is [long]) -and
            $json.abi -eq 2 -and $json.version -is [string] -and $json.version.Length -gt 0 -and $json.name -is [string] -and $json.name -ceq 'd07-client-restart' -and
            $json.package_version -is [string] -and $json.package_version -ceq $Version -and
            $json.target -is [string] -and $json.target -ceq 'app' -and $json.entry -is [string] -and
            $json.entry -ceq 'main.wang' -and $json.files -is [array] -and $json.files.Count -eq 1 -and
            $json.links -is [array] -and !$json.links.Count -and $json.required -is [array] -and !$json.required.Count) 'Wrong ordinary restart App identity.'
        ExactKeys $json.policy @('allow','deny','profiles') 'default App policy'
        Need ($json.policy.allow -is [array] -and !$json.policy.allow.Count -and
            $json.policy.deny -is [array] -and !$json.policy.deny.Count -and
            $json.policy.profiles -is [Collections.IDictionary] -and !$json.policy.profiles.Count) 'Nondefault restart App policy.'
        $file=$json.files[0]
        ExactKeys $file @('name','source') 'only authored App member'
        Need ($file.name -is [string] -and $file.name -ceq 'main.wang' -and
            $file.source -is [string] -and $file.source -ceq $utf8.GetString($Authored.Bytes)) 'App source differs from the held authored bytes.'
    }
    Confirm-RestartArchive $files.first $files.a_source '1.0.0'
    Confirm-RestartArchive $files.second $files.b_source '2.0.0'
    Need ($files.first.Sha256 -cne $files.second.Sha256) 'Restart App archives must differ.'
    $held=[ordered]@{}
    foreach ($role in $roles.Keys) { $held[$role]=$files[$role].Sha256 }
    if ($VerifyPreparedOnly) {
        [ordered]@{ schema='wang-ordinary-app-restart-prepared/1'; source=$spec.source; tree=$spec.tree
            plan_sha256=$PlanSha256; producer_sha256=$proof.Sha256; held_sha256=$held
            helpers=$usedHelpers; process_started=$false } | ConvertTo-Json -Depth 10 -Compress
        return
    }

    Initialize-ResumableJob
    Initialize-FocusedScratch
    Add-Type -TypeDefinition @'
using System;
using System.IO;
using System.Runtime.InteropServices;
using System.Text;
using Microsoft.Win32.SafeHandles;

public sealed class WangRestartRecord : IDisposable {
    [StructLayout(LayoutKind.Sequential)]
    private struct Info {
        public uint Attributes, CreationLow, CreationHigh, AccessLow, AccessHigh, WriteLow, WriteHigh;
        public uint Volume, SizeHigh, SizeLow, Links, IdHigh, IdLow;
    }
    [StructLayout(LayoutKind.Sequential)]
    private struct Disposition { public byte DeleteFile; }
    [DllImport("kernel32.dll", CharSet=CharSet.Unicode, ExactSpelling=true, SetLastError=true)]
    private static extern SafeFileHandle CreateFileW(string path,uint access,uint share,IntPtr security,
        uint mode,uint flags,IntPtr template);
    [DllImport("kernel32.dll", ExactSpelling=true, SetLastError=true)]
    private static extern bool GetFileInformationByHandle(SafeFileHandle file,out Info stat);
    [DllImport("kernel32.dll", CharSet=CharSet.Unicode, ExactSpelling=true, SetLastError=true)]
    private static extern uint GetFinalPathNameByHandleW(SafeFileHandle file,StringBuilder path,uint cap,uint flags);
    [DllImport("kernel32.dll", ExactSpelling=true, SetLastError=true)]
    private static extern bool SetFileInformationByHandle(SafeFileHandle file,int type,ref Disposition data,uint size);

    private readonly FileStream file;
    private readonly string path;
    private readonly byte[] expected;
    public string Identity { get; }

    private WangRestartRecord(string path,byte[] expected,bool deleting) {
        if (expected.Length!=52 || path.Length<7 || path[1]!=':' || path[2]!='\\' ||
            !String.Equals(Path.GetFullPath(path),path,StringComparison.Ordinal))
            throw new IOException("Invalid exact restart record role.");
        this.path=path;
        this.expected=(byte[])expected.Clone();
        var handle=CreateFileW(@"\\?\"+path,0x80000000u|(deleting?0x00010000u:0u),1,
            IntPtr.Zero,3,0x00200000u,IntPtr.Zero);
        try {
            if (handle.IsInvalid) throw new IOException("Could not hold exact restart record.");
            file=new FileStream(handle,FileAccess.Read);
            try { Identity=ReadIdentity(); Verify(); }
            catch { file.Dispose(); throw; }
        } catch { handle.Dispose(); throw; }
    }

    private string ReadIdentity() {
        var handle=file.SafeFileHandle;
        var actual=new StringBuilder(4096);
        uint n=GetFinalPathNameByHandleW(handle,actual,(uint)actual.Capacity,0);
        if (!GetFileInformationByHandle(handle,out var stat) || n==0 || n>=actual.Capacity ||
            !String.Equals(actual.ToString(),@"\\?\"+path,StringComparison.Ordinal) ||
            (stat.Attributes&0x410u)!=0 || stat.Links!=1 || (stat.IdHigh|stat.IdLow)==0 ||
            stat.SizeHigh!=0 || stat.SizeLow!=expected.Length)
            throw new IOException("Restart record is not the exact ordinary output.");
        return $"{stat.Volume:X8}:{stat.IdHigh:X8}{stat.IdLow:X8}";
    }

    public void Verify() {
        if (ReadIdentity()!=Identity) throw new IOException("Restart record identity changed.");
        var data=new byte[expected.Length];
        file.Position=0;
        file.ReadExactly(data);
        if (file.ReadByte()!=-1 || !data.AsSpan().SequenceEqual(expected))
            throw new IOException("Restart record bytes changed.");
        file.Position=0;
    }

    public static WangRestartRecord Hold(string path,byte[] expected) =>
        new WangRestartRecord(path,expected,false);

    // Both original objects and contents are checked before either handle
    // receives delete disposition. A replaced pathname is never removed.
    public static void Retire(string first,byte[] a,string aid,string second,byte[] b,string bid) {
        using var x=new WangRestartRecord(first,a,true);
        using var y=new WangRestartRecord(second,b,true);
        if (x.Identity!=aid || y.Identity!=bid || aid==bid)
            throw new IOException("Restart record custody changed before cleanup.");
        var mark=new Disposition { DeleteFile=1 };
        if (!SetFileInformationByHandle(x.file.SafeFileHandle,4,ref mark,1) ||
            !SetFileInformationByHandle(y.file.SafeFileHandle,4,ref mark,1))
            throw new IOException("Exact restart record cleanup refused.");
    }

    public void Dispose() { file.Dispose(); }
}
'@
    $local=Join-Path $ScratchRoot ('ordinary-app-restart-' + [Guid]::NewGuid().ToString('N'))
    $case=[pscustomobject]@{ Local=$local; Scratch=$null }
    $case.Scratch=[WangFocusedScratch]::Create($local)
    $systemRoot=[Environment]::GetFolderPath([Environment+SpecialFolder]::Windows)
    PlainDirectory $systemRoot
    $childEnv=[ordered]@{SystemRoot=$systemRoot; WINDIR=$systemRoot; TEMP=$local; TMP=$local}
    function Invoke-RestartPhase([string]$Mode,[string]$ExpectedOutput) {
        $child=Start-OrdinaryApp $files $local $childEnv $Mode
        try {
            $result=Complete $child
            $json=$result.Receipt | ConvertTo-Json -Depth 8 -Compress
            $verified=Read-WangJobEvidence -Bytes ($utf8.GetBytes($json)) -ExpectedStage "ordinary-app-$Mode" -ExpectedImageSha256 $files.consumer.Sha256 -ExpectedExit 0
            Need ($verified.Classification -ceq 'Natural' -and $verified.ActiveFinal -eq 0 -and
                $result.Receipt.reaped -and $result.RawErr.Length -eq 0 -and
                $utf8.GetString($result.RawOut) -ceq ($ExpectedOutput + $lf)) "Restart phase evidence mismatch: $Mode"
            return $result.Receipt
        } finally { Stop-Child $child }
    }
    $attempted=$true
    $writer=Invoke-RestartPhase 'restart-write' 'ordinary-app-restart-write/1 A=42 B=47'
    $settled=$true
    $aPath=Join-Path $local 'predecessor.wngr'
    $bPath=Join-Path $local 'accepted.wngr'
    $recordPaths=@([IO.Directory]::EnumerateFileSystemEntries($local) | Select-Object -First 3)
    Need ($recordPaths.Count -eq 2 -and $recordPaths -ccontains $aPath -and $recordPaths -ccontains $bPath) 'Unexpected restart state.'
    [byte[]]$aBytes=[Convert]::FromHexString('574E4752010E636C69656E742E72657374617274010000000200010000000404000000010000000200000004040000002A000000')
    [byte[]]$bBytes=[Convert]::FromHexString('574E4752010E636C69656E742E72657374617274010000000200010000000404000000020000000200000004040000002F000000')
    $aRecord=[WangRestartRecord]::Hold($aPath,$aBytes)
    $bRecord=[WangRestartRecord]::Hold($bPath,$bBytes)
    $aid=$aRecord.Identity; $bid=$bRecord.Identity
    $settled=$false
    $reader=Invoke-RestartPhase 'restart-read' 'ordinary-app-restart-read/1 cold=900 restored=47 main=52 frame=57'
    $settled=$true
    Need ($writer.pid -ne $reader.pid -or $writer.created_utc -cne $reader.created_utc) 'Expected different real process identities.'
    $aRecord.Verify(); $bRecord.Verify()
    $aRecord.Dispose(); $aRecord=$null
    $bRecord.Dispose(); $bRecord=$null
    $same=$case.Scratch.HoldSame()
    try { [WangRestartRecord]::Retire($aPath,$aBytes,$aid,$bPath,$bBytes,$bid) }
    finally { $same.Dispose() }
    Need (!(Test-Path -LiteralPath $aPath) -and !(Test-Path -LiteralPath $bPath)) 'Restart state cleanup did not retire.'
} finally {
    try {
        if ($aRecord) { $aRecord.Dispose() }
        if ($bRecord) { $bRecord.Dispose() }
        if ($case) {
            $scratch=Complete-FocusedScratch $case (!$attempted -or $settled) $false
            if ($scratch.status -cne 'removed_empty') { Write-Warning "Preserved restart scratch: $($scratch.status)" }
        }
    } finally {
        for ($i=$holds.Count-1; $i -ge 0; $i--) { $holds[$i].Dispose() }
    }
}
Need ($scratch.status -ceq 'removed_empty' -and $scratch.logical_bytes_after -eq 0) 'Restart scratch was not retired.'
[ordered]@{ schema='wang-ordinary-app-restart-assay-result/1'; source=$spec.source; tree=$spec.tree
    plan_sha256=$PlanSha256; producer_sha256=$proof.Sha256; held_sha256=$held; helpers=$usedHelpers
    writer=$writer; reader=$reader; scratch=$scratch; records=@(
        [ordered]@{kind='predecessor'; identity=$aid; bytes=$aBytes.Length; sha256=[Convert]::ToHexString([Security.Cryptography.SHA256]::HashData($aBytes))}
        [ordered]@{kind='accepted'; identity=$bid; bytes=$bBytes.Length; sha256=[Convert]::ToHexString([Security.Cryptography.SHA256]::HashData($bBytes))}
    ) } | ConvertTo-Json -Depth 12 -Compress
