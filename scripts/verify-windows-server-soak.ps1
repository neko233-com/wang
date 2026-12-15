#requires -Version 7.7
[CmdletBinding()]
param(
    [switch]$Execute,
    [ValidateSet('smoke-v1','trial-v1','qualification-v1')][string]$Profile,
    [string]$InputRoot,
    [string]$RunParent,
    [string]$RunName,
    [string]$ApprovedPinSha,
    [string]$ApprovedDriverSha
)
Set-StrictMode -Version Latest
$ErrorActionPreference='Stop'
if (!$Execute) { return }

$utf=[Text.UTF8Encoding]::new($false,$true)
$lf=[string][char]10
$held=[ordered]@{}
$pinPattern='^[A-F0-9]{64}$'
function Require([bool]$Ok,[string]$Message) { if (!$Ok) { throw $Message } }
function Plain([string]$Path,[bool]$Directory) {
    Require ($Path -cmatch '^[A-Za-z]:\\' -and [IO.Path]::GetFullPath($Path) -ceq $Path) 'Expected a canonical local absolute path.'
    Require ([IO.DriveInfo]::new([IO.Path]::GetPathRoot($Path)).DriveType -eq [IO.DriveType]::Fixed) 'Expected a fixed local drive.'
    $item=Get-Item -LiteralPath $Path -Force
    Require (($item -is [IO.DirectoryInfo]) -eq $Directory -and
        ($Directory -or $item -is [IO.FileInfo]) -and !$item.Attributes.HasFlag([IO.FileAttributes]::ReparsePoint)) 'Unexpected file type or file alias.'
    $parent=if ($Directory) { $item } else { $item.Directory }
    while ($parent) {
        Require (!$parent.Attributes.HasFlag([IO.FileAttributes]::ReparsePoint)) 'Reparse point in path.'
        $parent=$parent.Parent
    }
    $item
}
function Raw-Sha([byte[]]$Bytes) { [Convert]::ToHexString([Security.Cryptography.SHA256]::HashData($Bytes)) }
function Stream-Sha([IO.FileStream]$Stream) {
    $Stream.Position=0
    try { [Convert]::ToHexString([Security.Cryptography.SHA256]::HashData($Stream)) }
    finally { $Stream.Position=0 }
}
function Hold([string]$Path,[string]$Sha,[long]$Max) {
    Require (!$held.Contains($Path) -and $Sha -cmatch $pinPattern) 'Duplicate or unpinned input.'
    [void](Plain $Path $false)
    $stream=[IO.FileStream]::new($Path,[IO.FileMode]::Open,[IO.FileAccess]::Read,[IO.FileShare]::Read)
    try {
        Require ($stream.Length -ge 1 -and $stream.Length -le $Max -and (Stream-Sha $stream) -ceq $Sha) 'Frozen input mismatch.'
        $held.Add($Path,[ordered]@{sha=$Sha;stream=$stream;max=$Max})
    } catch { $stream.Dispose(); throw }
}
function Held-Bytes([string]$Path) {
    $entry=$held[$Path]
    Require ($entry.stream.Length -le 1MB) 'Only bounded metadata or source can be loaded into memory.'
    $bytes=[byte[]]::new([int]$entry.stream.Length)
    $entry.stream.Position=0
    $entry.stream.ReadExactly($bytes,0,$bytes.Length)
    $entry.stream.Position=0
    ,$bytes
}
function Recheck {
    foreach($path in @($held.Keys)) {
        [void](Plain $path $false)
        $entry=$held[$path]
        $fresh=[IO.FileStream]::new($path,[IO.FileMode]::Open,[IO.FileAccess]::Read,[IO.FileShare]::Read)
        try {
            Require ($fresh.Length -eq $entry.stream.Length -and (Stream-Sha $fresh) -ceq $entry.sha -and
                (Stream-Sha $entry.stream) -ceq $entry.sha) 'Input changed during the observation.'
        } finally { $fresh.Dispose() }
    }
}
function New-Bytes([string]$Path,[byte[]]$Bytes) {
    [void](Plain ([IO.Path]::GetDirectoryName($Path)) $true)
    $stream=[IO.FileStream]::new($Path,[IO.FileMode]::CreateNew,[IO.FileAccess]::Write,[IO.FileShare]::Read)
    try { $stream.Write($Bytes,0,$Bytes.Length); $stream.Flush($true) } finally { $stream.Dispose() }
}
function Json-New([string]$Path,$Value) {
    $bytes=$utf.GetBytes(($Value | ConvertTo-Json -Depth 10 -Compress)+$lf)
    Require ($bytes.Length -le 8MB) 'Receipt exceeds byte limit.'
    New-Bytes $Path $bytes
}
function Log-Hash([string]$Path) {
    [void](Plain $Path $false)
    (Get-FileHash -LiteralPath $Path -Algorithm SHA256).Hash
}
function Safe-Child([string]$Parent,[string]$Name) {
    Require ($Name -cmatch '^[A-Za-z0-9][A-Za-z0-9._-]{0,63}$' -and !$Name.EndsWith('.')) 'Unsafe private path component.'
    Join-Path $Parent $Name
}
function New-Dir([string]$Path) {
    [void](Plain ([IO.Path]::GetDirectoryName($Path)) $true)
    Require (!(Test-Path -LiteralPath $Path)) 'Run or private child already exists.'
    [void][IO.Directory]::CreateDirectory($Path)
    [void](Plain $Path $true)
}
function Exact-Set($Actual,[string[]]$Expected,[string]$Message) {
    Require ($Actual -is [Collections.IList] -and $Actual.Count -eq $Expected.Count -and
        !(Compare-Object -CaseSensitive @($Actual) $Expected)) $Message
}

try {
# All values in this executable receipt come from a separately frozen candidate
# intake. This is not a producer, Git trust decision, package build or install.
Require ($IsWindows -and [Runtime.InteropServices.RuntimeInformation]::ProcessArchitecture -eq 'X64' -and
    $Profile -cin @('smoke-v1','trial-v1','qualification-v1') -and
    $ApprovedPinSha -cmatch $pinPattern -and $ApprovedDriverSha -cmatch $pinPattern) 'Explicit Windows x64 profile and exact approvals are mandatory.'
[void](Plain $InputRoot $true)
[void](Plain $RunParent $true)
$run=Safe-Child $RunParent $RunName
Require (!(Test-Path -LiteralPath $run)) 'One-shot output already exists.'
Require (!$run.StartsWith($InputRoot+'\',[StringComparison]::OrdinalIgnoreCase) -and
    !$run.StartsWith(([IO.Path]::GetFullPath((Join-Path $PSScriptRoot '..'))+'\'),[StringComparison]::OrdinalIgnoreCase)) 'Output may not be in source or frozen inputs.'
Hold $PSCommandPath $ApprovedDriverSha 128KB
$pinPath=Join-Path $InputRoot 'pin.json'
Hold $pinPath $ApprovedPinSha 16KB

# Use the exact pure checked-in JSON intake. No function from either support file
# may be executed before its approved digest is pinned.
$validator=Join-Path $PSScriptRoot 'windows-soak-evidence.ps1'
# Read the pin first with a bounded duplicate-key check without evaluating helpers.
$pinText=$utf.GetString((Held-Bytes $pinPath))
$opts=[Text.Json.JsonDocumentOptions]::new()
$opts.MaxDepth=8
$pinDocument=[Text.Json.JsonDocument]::Parse($pinText,$opts)
try {
    function Pin-Node([Text.Json.JsonElement]$Node) {
        if ($Node.ValueKind -eq [Text.Json.JsonValueKind]::Object) {
            $seen=[Collections.Generic.HashSet[string]]::new([StringComparer]::OrdinalIgnoreCase)
            foreach($property in $Node.EnumerateObject()) {
                Require ($seen.Count -lt 32 -and $seen.Add($property.Name)) 'Duplicate or excessive input keys.'
                Pin-Node $property.Value
            }
        } elseif ($Node.ValueKind -eq [Text.Json.JsonValueKind]::Array) {
            Require ($Node.GetArrayLength() -le 32) 'Oversized input array.'
            foreach($element in $Node.EnumerateArray()) { Pin-Node $element }
        } elseif ($Node.ValueKind -eq [Text.Json.JsonValueKind]::String) {
            Require ($Node.GetString().Length -le 128) 'Oversized input string.'
        } else { throw 'Unexpected pin value.' }
    }
    Pin-Node $pinDocument.RootElement
} finally { $pinDocument.Dispose() }
$pin=$pinText | ConvertFrom-Json -AsHashtable -Depth 8 -DateKind String
Exact-Set @($pin.Keys) @('format','machine','profile','commit','tree','fixture_sha','cli_sha','player_sha','host_sha','archive_sha',
    'driver_support','source_sha','archive_paths','archive_required') 'Unexpected independent pin fields.'
Require ($pin.format -ceq 'wang-windows-soak-input/1' -and $pin.profile -ceq $Profile -and
    $pin.machine -is [string] -and $pin.machine -ceq [Environment]::MachineName -and
    $pin.commit -cmatch '^[a-f0-9]{40}$' -and $pin.tree -cmatch '^[a-f0-9]{40}$') 'Candidate, profile or machine approval mismatch.'
foreach($field in 'fixture_sha','cli_sha','player_sha','host_sha','archive_sha') {
    Require ($pin[$field] -is [string] -and $pin[$field] -cmatch $pinPattern) 'Missing candidate hash.'
}
Require ($pin.cli_sha -cne $pin.player_sha -and $pin.player_sha -cne $pin.host_sha) 'Distinct role images required.'
Exact-Set @($pin.driver_support.Keys) @('validator','observer','job_helper') 'Wrong helper pins.'
Exact-Set @($pin.source_sha.Keys) @('main','fallback','manifest','server','framing','binary') 'Wrong fixed source pins.'
Exact-Set @($pin.archive_paths.Keys) @('main','server','framing','binary') 'Wrong archive source route pins.'
Require ($pin.archive_paths.main -ceq 'main.wang') 'Unexpected fixture entry name.'
foreach($name in 'server','framing','binary') {
    $value=$pin.archive_paths[$name]
    Require ($value -is [string] -and $value -cmatch ('^(?:[A-Za-z0-9_-]+/){0,4}'+$name+'\.wang$')) 'Unverified archive module path.'
}
Require ($pin.archive_required -is [Collections.IList] -and $pin.archive_required.Count -le 12) 'Unverified archive capability set.'
$requiredSeen=[Collections.Generic.HashSet[string]]::new([StringComparer]::Ordinal)
foreach($name in $pin.archive_required) {
    Require ($name -is [string] -and $name -cmatch '^[A-Za-z][A-Za-z0-9._-]{0,31}$' -and $requiredSeen.Add($name)) 'Unexpected archive capability.'
}

$root=[IO.Path]::GetFullPath((Join-Path $PSScriptRoot '..'))
$fixture=Join-Path $root 'tests\fixtures\windows-server-soak-v1'
$stdlib=Join-Path $root 'crates\wang-core\stdlib'
$paths=[ordered]@{main=(Join-Path $fixture 'main.wang');fallback=(Join-Path $fixture 'host-fallback.wang');
    manifest=(Join-Path $fixture 'wang.toml');server=(Join-Path $stdlib 'server.wang');
    framing=(Join-Path $stdlib 'framing.wang');binary=(Join-Path $stdlib 'binary.wang')}
foreach($name in $paths.Keys) { Hold $paths[$name] $pin.source_sha[$name] 512KB }
$fixtureRecord="main.wang=$($pin.source_sha.main)$lf"+"host-fallback.wang=$($pin.source_sha.fallback)$lf"+"wang.toml=$($pin.source_sha.manifest)$lf"
Require ((Raw-Sha ($utf.GetBytes($fixtureRecord))) -ceq $pin.fixture_sha) 'Fixture digest differs.'
$cli=Join-Path $InputRoot 'wang.exe'
$player=Join-Path $InputRoot 'player\host-fallback.exe'
$hostDll=Join-Path $InputRoot 'wang_host.dll'
$archive=Join-Path $InputRoot 'service.wanglib'
Require (!(Test-Path -LiteralPath (Join-Path (Split-Path $player -Parent) 'wang_host.dll'))) 'Unexpected sibling Host DLL.'
Hold $cli $pin.cli_sha 128MB
Hold $player $pin.player_sha 128MB
Hold $hostDll $pin.host_sha 128MB
Hold $archive $pin.archive_sha 1MB
$jobHelper=Join-Path $PSScriptRoot 'verify-windows-resumable-tasks.ps1'
$observer=Join-Path $PSScriptRoot 'support\windows-server-soak-observer.cs'
Hold $validator $pin.driver_support.validator 64KB
$token=$null;$parseErrors=$null
$valAst=[Management.Automation.Language.Parser]::ParseInput($utf.GetString((Held-Bytes $validator)),[ref]$token,[ref]$parseErrors)
Require (!$parseErrors.Count -and $valAst.EndBlock.Statements.Count -gt 0 -and
    !@($valAst.EndBlock.Statements | Where-Object { $_ -isnot [Management.Automation.Language.FunctionDefinitionAst] }).Count) 'Validator must contain only functions.'

Hold $jobHelper $pin.driver_support.job_helper 128KB
Hold $observer $pin.driver_support.observer 64KB

# Verify ordinary ABI2 wire, exact source bytes, no added source/fallback, and
# the complete four known import edges. Then run only via the real checked host.
$arc=Held-Bytes $archive
Require ($arc.Length -gt 8 -and $utf.GetString($arc,0,8) -ceq ('WANGLIB'+[char]1)) 'Not a Wang archive.'
$wireText=$utf.GetString($arc,8,$arc.Length-8)
$wireDoc=[Text.Json.JsonDocument]::Parse($wireText,$opts)
try {
    function Wire-Unique([Text.Json.JsonElement]$Node) {
        if ($Node.ValueKind -eq [Text.Json.JsonValueKind]::Object) {
            $seen=[Collections.Generic.HashSet[string]]::new([StringComparer]::OrdinalIgnoreCase)
            foreach($property in $Node.EnumerateObject()) {
                Require ($seen.Count -lt 24 -and $seen.Add($property.Name)) 'Duplicate or excessive archive fields.'
                Wire-Unique $property.Value
            }
        } elseif ($Node.ValueKind -eq [Text.Json.JsonValueKind]::Array) {
            Require ($Node.GetArrayLength() -le 24) 'Oversized archive array.'
            foreach($element in $Node.EnumerateArray()) { Wire-Unique $element }
        }
    }
    Wire-Unique $wireDoc.RootElement
} finally { $wireDoc.Dispose() }
$wire=$wireText | ConvertFrom-Json -AsHashtable -Depth 8 -DateKind String
Require ($wire.format -ceq 'wanglib/1' -and ($wire.abi -is [int] -or $wire.abi -is [long]) -and $wire.abi -eq 2 -and
    $wire.name -ceq 'windows-server-soak-v1' -and $wire.package_version -ceq '1.0.0' -and
    $wire.target -ceq 'server' -and $wire.entry -ceq 'main.wang' -and $wire.files.Count -eq 4 -and
    $wire.links.Count -eq 4 -and $wire.policy -is [Collections.IDictionary] -and
    $wire.policy.allow -is [Collections.IList] -and $wire.policy.allow.Count -eq 0 -and
    $wire.policy.deny -is [Collections.IList] -and $wire.policy.deny.Count -eq 0 -and
    $wire.policy.profiles -is [Collections.IDictionary] -and $wire.policy.profiles.Count -eq 0) 'Unexpected server ABI2 package/policy.'
Exact-Set @($wire.policy.Keys) @('allow','deny','profiles') 'Unexpected default policy fields.'
Exact-Set @($wire.required) @($pin.archive_required) 'Archive capability set differs.'
$cFiles=[Collections.Generic.Dictionary[string,string]]::new([StringComparer]::Ordinal)
foreach($entry in $wire.files) {
    Require ($entry.name -is [string] -and $entry.source -is [string] -and $cFiles.TryAdd($entry.name,$entry.source)) 'Duplicate or malformed archive file.'
}
foreach($key in 'main','server','framing','binary') {
    $archiveName=$pin.archive_paths[$key]
    Require ($cFiles.ContainsKey($archiveName) -and (Raw-Sha ($utf.GetBytes($cFiles[$archiveName]))) -ceq $pin.source_sha[$key]) 'Archive source bytes differ.'
}
$expectedEdges=@(
    "$($pin.archive_paths.main)|server|$($pin.archive_paths.server)"
    "$($pin.archive_paths.server)|binary|$($pin.archive_paths.binary)"
    "$($pin.archive_paths.server)|framing|$($pin.archive_paths.framing)"
    "$($pin.archive_paths.framing)|binary|$($pin.archive_paths.binary)"
)
$wireEdges=@(foreach($edge in $wire.links) { "$($edge.from)|$($edge.package)|$($edge.to)" })
Exact-Set $wireEdges $expectedEdges 'Archive edges differ.'

. ([scriptblock]::Create($utf.GetString((Held-Bytes $validator))))
$helperText=$utf.GetString((Held-Bytes $jobHelper))
$tokens=$null;$errors=$null
$helperAst=[Management.Automation.Language.Parser]::ParseInput($helperText,[ref]$tokens,[ref]$errors)
Require (!$errors.Count -and !('WangResumableJob' -as [type]) -and !('WangSoakObserver' -as [type])) 'Unexpected shared helper state.'
foreach($name in 'Initialize-ResumableJob','Get-ResumableLaunchMode') {
    $decl=@($helperAst.EndBlock.Statements | Where-Object {
        $_ -is [Management.Automation.Language.FunctionDefinitionAst] -and $_.Name -ceq $name
    })
    Require ($decl.Count -eq 1) 'Missing unique checked-in Job definition.'
    . ([scriptblock]::Create($decl[0].Extent.Text))
}
Require ((Get-ResumableLaunchMode) -ceq 'BeforeExecution') 'Required BeforeExecution API not available.'
Initialize-ResumableJob
Add-Type -TypeDefinition ($utf.GetString((Held-Bytes $observer)))
[void][WangSoakObserver]::PeEnd($held[$cli].stream,$false)
Require ([WangSoakObserver]::EmbeddedHost($held[$player].stream,$held[$hostDll].stream) -ceq $pin.host_sha) 'Actual embedded Host DLL differs.'
Recheck

function Remaining($Scope,[long]$Until,[int]$Cap) {
    $left=[Math]::Min($Scope.limit,$Until)-$Scope.watch.ElapsedMilliseconds
    Require ($left -gt 0) 'Owned phase deadline.'
    [int][Math]::Min($Cap,$left)
}
function Read-HeldMembership($Scope) {
    # These three readings are not atomic. Keep the boundaries and never
    # explain a veto using a later sample as though it were the same poll.
    $m=[ordered]@{start_ms=$Scope.watch.ElapsedMilliseconds;end_ms=$null;
        active_before=$null;active_after=$null;pids=$null;consistent=$false;root_listed=$null;errors=[ordered]@{}}
    try { $m.active_before=$Scope.job.Active } catch { $m.errors['active_before']=$_.Exception.Message }
    try { $m.pids=@($Scope.job.LivePids()) } catch { $m.errors['pids']=$_.Exception.Message }
    try { $m.active_after=$Scope.job.Active } catch { $m.errors['active_after']=$_.Exception.Message }
    $m.end_ms=$Scope.watch.ElapsedMilliseconds
    if ($null -ne $m.pids -and $null -ne $Scope.record.pid) {
        $m.root_listed=$Scope.record.pid -in $m.pids
    }
    $m.consistent=($m.errors.Count -eq 0 -and $m.active_before -eq $m.active_after -and
        $m.active_before -eq $m.pids.Count)
    $m
}
function Read-HeldCustody($Scope) {
    $row=[ordered]@{elapsed_ms=$Scope.watch.ElapsedMilliseconds;end_ms=$null;pid=$null;creation_filetime=$null;image=$null;
        native_wait_zero=$null;native_exit_rc=$null;managed_has_exited=$null;managed_exit_rc=$null;
        job_active=$null;job_member=$null;job_membership=$null;same_managed_handle=$null;errors=[ordered]@{}}
    if ($null -ne $Scope.proc) {
        try { $row.managed_has_exited=$Scope.proc.HasExited } catch { $row.errors['managed_has_exited']=$_.Exception.Message }
        if ($row.managed_has_exited -eq $true) {
            try { $row.managed_exit_rc=$Scope.proc.ExitCode } catch { $row.errors['managed_exit_rc']=$_.Exception.Message }
        }
    }
    if ($null -ne $Scope.handle) {
        try { $row.job_member=$Scope.job.ContainsHandle($Scope.handle) } catch { $row.errors['job_member']=$_.Exception.Message }
        try { $row.same_managed_handle=[object]::ReferenceEquals($Scope.handle,$Scope.proc.SafeHandle) }
        catch { $row.errors['same_managed_handle']=$_.Exception.Message }
        try { $row.pid=[WangSoakObserver]::ProcessId($Scope.handle) } catch { $row.errors['pid']=$_.Exception.Message }
        try { $row.creation_filetime=[WangSoakObserver]::StartFileTime($Scope.handle) }
        catch { $row.errors['creation_filetime']=$_.Exception.Message }
        try { $row.image=[WangSoakObserver]::Image($Scope.handle) } catch { $row.errors['image']=$_.Exception.Message }
        try { $row.native_wait_zero=[WangSoakObserver]::WaitZero($Scope.handle) }
        catch { $row.errors['native_wait_zero']=$_.Exception.Message }
        if ($null -ne $row.native_wait_zero -and $row.native_wait_zero -eq 0) {
            try { $row.native_exit_rc=[WangSoakObserver]::ExitWhenSignaled($Scope.handle) }
            catch { $row.errors['native_exit_rc']=$_.Exception.Message }
        }
    }
    $row.job_membership=Read-HeldMembership $Scope
    $row.job_active=$row.job_membership.active_after
    $row.end_ms=$Scope.watch.ElapsedMilliseconds
    $row
}
function Same-HeldRoot($Scope,$Row) {
    $Row.same_managed_handle -eq $true -and $Row.pid -eq $Scope.record.pid -and
        $Row.creation_filetime -eq $Scope.born -and $Scope.born -gt 0
}
function Alive($Scope) {
    # Read each original veto independently and preserve the timing of the poll.
    # A follow-up custody snapshot is explicitly not the original poll.
    $at=$Scope.watch.ElapsedMilliseconds
    $exited=$null; $active=$null; $member=$null; $created=$null
    $exitError=$null; $activeError=$null; $memberError=$null; $creationError=$null
    try { $exited=$Scope.proc.HasExited } catch { $exitError=$_.Exception.Message }
    try { $active=$Scope.job.Active } catch { $activeError=$_.Exception.Message }
    try { $member=$Scope.job.ContainsHandle($Scope.handle) } catch { $memberError=$_.Exception.Message }
    try { $created=[WangSoakObserver]::StartFileTime($Scope.handle) } catch { $creationError=$_.Exception.Message }
    $failed=if ($exitError -or $exited -ne $false) { 'managed_has_exited' }
        elseif ($activeError -or $active -ne 1) { 'job_active_not_one' }
        elseif ($memberError -or $member -ne $true) { 'same_job_membership' }
        elseif ($creationError -or $created -ne $Scope.born) { 'raw_creation_filetime' }
    if ($failed) {
        $Scope.record.first_identity_failure=[ordered]@{first_predicate=$failed;poll_start_ms=$at;
            poll_end_ms=$Scope.watch.ElapsedMilliseconds;managed_has_exited=$exited;job_active=$active;
            same_job_member=$member;raw_creation_filetime=$created;admitted_creation_filetime=$Scope.born;
            errors=[ordered]@{managed_has_exited=$exitError;job_active=$activeError;same_job_member=$memberError;
                raw_creation_filetime=$creationError};
            followup_held_custody=(Read-HeldCustody $Scope)}
        throw "Owned service identity or membership changed: $failed."
    }
    if ($Scope.stdout.Drain.IsFaulted) { $Scope.stdout.Drain.GetAwaiter().GetResult() }
    if ($Scope.stderr.Drain.IsFaulted) { $Scope.stderr.Drain.GetAwaiter().GetResult() }
    [void](Remaining $Scope $Scope.limit 1)
}
function Await-Time($Scope,[long]$When,[long]$Last) {
    while ($Scope.watch.ElapsedMilliseconds -lt $When) {
        Alive $Scope
        $delta=$When-$Scope.watch.ElapsedMilliseconds
        if ($delta -gt 0) { Start-Sleep -Milliseconds ([int][Math]::Min(25,$delta)) }
    }
    Require ($Scope.watch.ElapsedMilliseconds -le $Last) 'Missed monotonic work/sample deadline.'
}
function Marker($Scope,[int]$Ordinal,[string]$Pattern,[long]$Until) {
    while ($true) {
        Alive $Scope
        $lines=@($Scope.stdout.Lines())
        if ($lines.Count -gt $Ordinal) {
            Require ($Scope.watch.ElapsedMilliseconds -le $Until) 'Service marker missed its phase deadline.'
            Require ($lines.Count -eq ($Ordinal+1) -and $lines[$Ordinal] -cmatch $Pattern) 'Wrong or out-of-order service marker.'
            return $lines[$Ordinal]
        }
        Start-Sleep -Milliseconds (Remaining $Scope $Until 10)
    }
}
function Wait-HostNotice($Scope,[string]$Expected,[long]$Until) {
    while ($true) {
        Alive $Scope
        [void](Remaining $Scope $Until 1)
        $observed=@($Scope.stderr.Lines())
        if ($observed.Count -ne 0) {
            Require ($observed.Count -eq 1 -and $observed[0] -ceq $Expected) 'Actual same-archive Host install notice differs.'
            return
        }
        Start-Sleep -Milliseconds (Remaining $Scope $Until 10)
    }
}
function Metrics($Scope) {
    Alive $Scope
    $Scope.proc.Refresh()
    $rss=[long]$Scope.proc.WorkingSet64
    $handles=[int]$Scope.proc.HandleCount
    $threads=[int]$Scope.proc.Threads.Count
    Require ($rss -gt 0 -and $handles -gt 0 -and $threads -gt 0) 'Invalid kernel process metrics.'
    [ordered]@{rss=$rss;handles=$handles;threads=$threads}
}
function Percentile([long[]]$Sorted,[int]$Pct) {
    $index=[int][Math]::Ceiling(($Sorted.Length*$Pct)/100.0)-1
    $Sorted[$index]
}
function Trace-Line([IO.FileStream]$Stream,$Value) {
    $bytes=$utf.GetBytes(($Value | ConvertTo-Json -Depth 8 -Compress)+$lf)
    Require ($bytes.Length -le 16384 -and $Stream.Length+$bytes.Length -le 32MB) 'Owned minute trace limit.'
    $Stream.Write($bytes,0,$bytes.Length)
    $Stream.Flush($true)
}
function Child-Info([string]$Image,[string[]]$Arguments,[string]$Cwd,[string]$Iso,[bool]$Hosted) {
    $si=[Diagnostics.ProcessStartInfo]::new($Image)
    $si.UseShellExecute=$false
    $si.CreateNoWindow=$true
    $si.WorkingDirectory=$Cwd
    $si.RedirectStandardInput=$true
    $si.RedirectStandardOutput=$true
    $si.RedirectStandardError=$true
    $si.StartSuspended=$true
    if ($si.PSObject.Properties['KillOnParentExit']) { $si.KillOnParentExit=$true }
    foreach($item in $Arguments) { $si.ArgumentList.Add($item) }
    $si.Environment.Clear()
    foreach($key in 'SystemRoot','WINDIR','SystemDrive') {
        $value=[Environment]::GetEnvironmentVariable($key)
        Require (![string]::IsNullOrWhiteSpace($value)) 'Missing base Windows environment.'
        $si.Environment[$key]=$value
    }
    $si.Environment['PATH']=Join-Path $si.Environment['SystemRoot'] 'System32'
    $si.Environment['HOME']=Join-Path $Iso 'home'
    $si.Environment['USERPROFILE']=$si.Environment['HOME']
    $si.Environment['WANG_HOME']=Join-Path $Iso 'wang'
    $si.Environment['LOCALAPPDATA']=Join-Path $Iso 'local'
    $si.Environment['APPDATA']=Join-Path $Iso 'roam'
    $si.Environment['TEMP']=Join-Path $Iso 'tmp'
    $si.Environment['TMP']=$si.Environment['TEMP']
    $si.Environment['GIT_ALLOW_PROTOCOL']='none'
    if ($Hosted) {
        Require ($si.Environment['TEMP'].Length -lt 230) 'Owned Host extraction path too long.'
        $si.Environment['WANG_PLUGIN']=$archive
        $si.Environment['WANG_PLUGIN_ONCE']='1'
    }
    $si
}
function Host-Module($Scope,[string]$Iso) {
    Alive $Scope
    $Scope.proc.Refresh()
    $loaded=@($Scope.proc.Modules | Where-Object { $_.ModuleName -ieq 'wang_host.dll' })
    Require ($loaded.Count -eq 1 -and $loaded[0].BaseAddress -ne [IntPtr]::Zero) 'Expected one actual loaded Wang Host module in the owned PE.'
    $hostPath=$loaded[0].FileName
    $tmp=Join-Path $Iso 'tmp'
    $hostDir=[IO.Path]::GetDirectoryName($hostPath)
    Require ([IO.Path]::GetDirectoryName($hostDir) -ieq $tmp -and
        [IO.Path]::GetFileName($hostDir) -match '^wgh[A-Fa-f0-9]{1,12}\.tmp$' -and
        [IO.Path]::GetFileName($hostPath) -ieq 'wang_host.dll') 'Actual Host was not loaded from the owned extraction directory.'
    Require ((Log-Hash $hostPath) -ceq $pin.host_sha) 'Loaded Host module bytes differ.'
    $hostPath
}
function Complete-Text([string]$Path,[string[]]$Lines) {
    $actual=$utf.GetString([IO.File]::ReadAllBytes($Path))
    $normal=$actual.Replace(([string][char]13+[char]10),$lf)
    $want=if ($Lines.Count -eq 0) { '' } else { ($Lines -join $lf)+$lf }
    Require ($normal -ceq $want) 'Unexpected child output besides exact observed protocol.'
}

function Invoke-Role([int]$Role,[int]$Buckets,[int]$SpanMs,[int]$PackageCount) {
    $hosted=$Role -eq 2
    $label=if ($hosted) { 'native-player-hosted-abi2' } else { 'source-vm' }
    $exe=if ($hosted) { $player } else { $cli }
    $argv=if ($hosted) { [string[]]@() } else { [string[]]@('run',$paths.main) }
    $iso=Join-Path $run $label
    New-Dir $iso
    foreach($name in 'cwd','home','wang','local','roam','tmp') { New-Dir (Join-Path $iso $name) }
    $cwd=Join-Path $iso 'cwd'
    $out=Join-Path $iso 'stdout.raw'
    $err=Join-Path $iso 'stderr.raw'
    $trace=Join-Path $iso 'buckets.jsonl'
    $scope=[ordered]@{job=[WangResumableJob]::new();watch=[Diagnostics.Stopwatch]::StartNew();
        limit=([long]$Buckets*$SpanMs+50000);proc=$null;handle=$null;born=0L;stdout=$null;stderr=$null;
        expiry=$null;release_requested=$false;record=$null}
    $roleWall=[DateTime]::UtcNow
    $client=[WangSoakObserver+OwnedPeer[]]::new(4)
    $lines=[Collections.Generic.List[string]]::new()
    $roleRows=[Collections.Generic.List[object]]::new()
    $jobEvidence=[ordered]@{mode='BeforeExecution';pid=$null;start_filetime=$null;image=$null;root_rc=$null;
       stdout_eof=$false;stderr_eof=$false;active_at_exit=$null;active_final=$null;natural=$false;forced=$false;deadline_fired=$false;
       stage='admission';first=$null;cleanup=$null;admission_custody=$null;first_identity_failure=$null;terminal_custody=$null;
       pre_cleanup_custody=$null;pre_cleanup_spontaneous_rc=$null;forced_cleanup_custody=$null;post_forced_cleanup_observed_rc=$null}
    $scope.record=$jobEvidence
    $traceStream=$null
    try {
        $si=Child-Info $exe $argv $cwd $iso $hosted
        Require ($scope.job.Active -eq 0) 'New private Job is not empty.'
        $scope.proc=$scope.job.Start($si)
        $scope.expiry=[WangSoakObserver+Deadline]::new($scope.job,(Remaining $scope $scope.limit 259250000))
        # Keep this single Process-owned SafeProcessHandle through EOF and Job
        # cleanup. The diagnostics never open a PID again or close its handle.
        $scope.handle=$scope.proc.SafeHandle
        $jobEvidence.pid=$scope.proc.Id
        $scope.born=[WangSoakObserver]::StartFileTime($scope.handle)
        $jobEvidence.start_filetime=$scope.born
        $jobEvidence.image=[WangSoakObserver]::Image($scope.handle)
        $admitted=Read-HeldCustody $scope
        $jobEvidence.admission_custody=$admitted
        Require ($jobEvidence.image -ieq $exe -and $admitted.image -ieq $exe -and (Same-HeldRoot $scope $admitted) -and
            $admitted.native_wait_zero -eq 258 -and $admitted.managed_has_exited -eq $false -and $admitted.job_member -eq $true -and
            $admitted.job_membership.consistent -and $admitted.job_membership.root_listed -eq $true -and
            $admitted.job_membership.active_before -eq 1 -and $scope.job.Active -eq 1) 'Suspended Job image or ownership differs.'
        $scope.proc.StandardInput.Close()
        $scope.stdout=[WangSoakObserver+Pipe]::new($scope.proc.StandardOutput.BaseStream,$out)
        $scope.stderr=[WangSoakObserver+Pipe]::new($scope.proc.StandardError.BaseStream,$err)
        $traceStream=[IO.FileStream]::new($trace,[IO.FileMode]::CreateNew,[IO.FileAccess]::Write,[IO.FileShare]::Read)
        Json-New (Join-Path $iso 'admitted.json') $jobEvidence
        [void](Remaining $scope 15000 1)
        $scope.handle.Resume()
        $jobEvidence.stage='health'
        $ready=Marker $scope 0 '^SOAK/1 READY 127\.0\.0\.1:[1-9][0-9]{0,4}$' 15000
        $lines.Add($ready)
        $port=[int]($ready.Split(':')[-1])
        Require ($port -le 65535) 'READY did not identify an IPv4 loopback port.'
        $loadedHostPath=$null
        $notice='[wang-host] installed windows-server-soak-v1 v1.0.0 (4 module(s), entry main.wang)'
        if ($hosted) {
            $loadedHostPath=Host-Module $scope $iso
            # The owned pipes are independent: seeing READY on stdout does not
            # imply the earlier host line has drained from stderr already.
            $noticeBy=[Math]::Min(18500,($scope.watch.ElapsedMilliseconds+1500))
            Wait-HostNotice $scope $notice $noticeBy
        }
        $health=[WangSoakObserver]::Open($port,$scope.proc.Id,(Remaining $scope 20000 1000))
        try {
            $healthEcho=[WangSoakObserver]::Exchange($health,0,$Role,(Remaining $scope 20000 1000))
            $healthSha=Raw-Sha $healthEcho.Received
            $healthClientPort=$health.ClientPort
        } finally { $health.Dispose() }
        $grace=$scope.watch.ElapsedMilliseconds+250
        Await-Time $scope $grace ($grace+750)
        New-Bytes (Join-Path $cwd 'begin.work') ([byte[]]@())
        $lines.Add((Marker $scope 1 '^SOAK/1 BEGIN 0$' 22000))
        $quiet=Metrics $scope
        $quietBefore=[ordered]@{connections=0;handles=$quiet.handles;threads=$quiet.threads}
        Json-New (Join-Path $iso 'health.json') ([ordered]@{pid=$scope.proc.Id;port=$port;
            established_client_port=$healthClientPort;health_echo_sha=$healthSha;
            host_loaded_path=$loadedHostPath;host_loaded_sha=$(if($hosted){$pin.host_sha}else{$null});
            installed_entry=$(if($hosted){'main.wang'}else{$null});quiet_before=$quietBefore})
        $base=[long]$scope.watch.ElapsedMilliseconds
        $epoch=[DateTime]::UtcNow
        $seq=0L
        $jobEvidence.stage='steady'
        for($bucket=1;$bucket -le $Buckets;$bucket++) {
            $start=$base+([long]$bucket-1)*$SpanMs
            $end=$start+$SpanMs
            $sampleSlack=if($SpanMs -eq 60000){5000}else{750}
            for($p=0;$p -lt $client.Length;$p++) {
                $client[$p]=[WangSoakObserver]::Open($port,$scope.proc.Id,(Remaining $scope ($start+1000) 500))
            }
            $tuples=@($client | ForEach-Object {
                Require ($_.OwnerPid -eq $scope.proc.Id -and $_.ServerPort -eq $port) 'Established peer proof belongs to a different service.'
                $_.ClientPort
            })
            $sendDigest=[Security.Cryptography.IncrementalHash]::CreateHash([Security.Cryptography.HashAlgorithmName]::SHA256)
            $echoDigest=[Security.Cryptography.IncrementalHash]::CreateHash([Security.Cryptography.HashAlgorithmName]::SHA256)
            $rtt=[long[]]::new($PackageCount)
            $firstSeq=$seq+1
            try {
                for($p=0;$p -lt $PackageCount;$p++) {
                    $target=$start+[long][Math]::Floor((($p+1)*($SpanMs-500.0))/$PackageCount)
                    Await-Time $scope $target ([Math]::Min($target+450,$end-25))
                    $seq++
                    $response=[WangSoakObserver]::Exchange($client[$p%4],$seq,$Role,(Remaining $scope $end 1000))
                    $sendDigest.AppendData($response.Sent)
                    $echoDigest.AppendData($response.Received)
                    $rtt[$p]=$response.Microseconds
                }
                Require ($scope.watch.ElapsedMilliseconds -lt $end) 'Completed work outside its own bucket.'
                $sSha=[Convert]::ToHexString($sendDigest.GetHashAndReset())
                $eSha=[Convert]::ToHexString($echoDigest.GetHashAndReset())
            } finally { $echoDigest.Dispose();$sendDigest.Dispose() }
            $retain=if($bucket -eq $Buckets){1}else{0}
            for($p=$retain;$p -lt $client.Length;$p++) { $client[$p].Dispose();$client[$p]=$null }
            Await-Time $scope $end ($end+$sampleSlack)
            $m=Metrics $scope
            $actual=[long]$scope.watch.ElapsedMilliseconds-$base
            $wall=([DateTime]::UtcNow-$epoch).TotalMilliseconds
            Require ($actual -le ([long]$bucket*$SpanMs+$sampleSlack) -and [Math]::Abs($wall-$actual) -le 5000) 'Real elapsed/wall sample disagreed.'
            $sorted=[long[]]$rtt.Clone()
            [Array]::Sort($sorted)
            $row=[ordered]@{minute=$bucket;elapsed_ms=$actual;pid=$scope.proc.Id;start_filetime=$scope.born;
                rss_bytes=$m.rss;handles=$m.handles;threads=$m.threads;sent=$PackageCount;echoed=$PackageCount;faults=0;
                first_seq=$firstSeq;last_seq=$seq;sent_sha=$sSha;echo_sha=$eSha;p50_us=(Percentile $sorted 50);
                p95_us=(Percentile $sorted 95);p99_us=(Percentile $sorted 99)}
            Trace-Line $traceStream ([ordered]@{profile=$Profile;sample=$row;
                server_port=$port;established_client_ports=$tuples;rtt_us=$rtt})
            $roleRows.Add($row)
        }

        $traffic=[long]$scope.watch.ElapsedMilliseconds-$base
        $jobEvidence.stage='drain'
        $request=[long]$scope.watch.ElapsedMilliseconds
        New-Bytes (Join-Path $cwd 'drain.request') ([byte[]]@())
        $draining=Marker $scope 2 '^SOAK/1 DRAINING [1-4]$' ($request+1200)
        $lines.Add($draining)
        $accepted=[int]($draining.Split(' ')[-1])
        $drainClientPort=$client[0].ClientPort
        $last=[WangSoakObserver]::Exchange($client[0],($seq+1),$Role,(Remaining $scope ($request+1750) 750))
        $client[0].Dispose();$client[0]=$null
        $drained=Marker $scope 3 '^SOAK/1 DRAINED 0 0 [0-9]{1,7}$' ($request+4500)
        $lines.Add($drained)
        $drainedAt=[long]$scope.watch.ElapsedMilliseconds-$base
        Require (([int]($drained.Split(' ')[-1])) -lt 2000000) 'Shutdown did not prove voluntary drain inside service grace.'
        [WangSoakObserver]::ListenProof($port,$scope.proc.Id,$false)
        $quietDeadline=$scope.watch.ElapsedMilliseconds+2000
        do {
            $after=Metrics $scope
            if ($after.handles -le $quiet.handles -and $after.threads -le $quiet.threads) { break }
            Start-Sleep -Milliseconds (Remaining $scope $quietDeadline 25)
        } while ($true)
        [WangSoakObserver]::ListenProof($port,$scope.proc.Id,$false)
        $quietAfter=[ordered]@{connections=0;handles=$after.handles;threads=$after.threads}
        Json-New (Join-Path $iso 'drain.json') ([ordered]@{port=$port;retained_client_port=$drainClientPort;
            last_echo_sha=(Raw-Sha $last.Received);
            in_flight=$accepted;reported_elapsed_us=[int]($drained.Split(' ')[-1]);
            owner_table_listener_absent=$true;quiet_after=$quietAfter})
        New-Bytes (Join-Path $cwd 'release.root') ([byte[]]@())
        $scope.release_requested=$true
        $quit=$scope.watch.ElapsedMilliseconds+8000
        Require ($scope.proc.WaitForExit((Remaining $scope $quit 8000))) 'Root did not exit naturally at release.'
        $exitAt=[long]$scope.watch.ElapsedMilliseconds-$base
        $jobEvidence.root_rc=$scope.proc.ExitCode
        $jobEvidence.active_at_exit=$scope.job.Active
        $pumps=[Threading.Tasks.Task[]]@($scope.stdout.Drain,$scope.stderr.Drain)
        Require ([Threading.Tasks.Task]::WaitAll($pumps,(Remaining $scope $quit 8000))) 'Both owned output streams must reach actual EOF.'
        $jobEvidence.stdout_eof=$pumps[0].IsCompletedSuccessfully
        $jobEvidence.stderr_eof=$pumps[1].IsCompletedSuccessfully
        # Keep the literal immediately-after-WaitForExit kernel snapshot.
        # Accounting may momentarily retain the known root after its exit.
        Require ($jobEvidence.active_at_exit -in @(0,1)) 'Unexpected process count at the root exit observation.'
        while ($scope.job.Active -ne 0) {
            Start-Sleep -Milliseconds (Remaining $scope $quit 10)
        }
        [void](Remaining $scope $quit 1)
        $terminal=Read-HeldCustody $scope
        $jobEvidence.terminal_custody=$terminal
        $jobEvidence.active_final=$terminal.job_membership.active_after
        $jobEvidence.natural=(!$jobEvidence.forced -and !$scope.expiry.Fired -and (Same-HeldRoot $scope $terminal) -and
            $terminal.native_wait_zero -eq 0 -and $null -ne $terminal.native_exit_rc -and $terminal.native_exit_rc -eq $jobEvidence.root_rc -and
            $terminal.managed_has_exited -eq $true -and $terminal.managed_exit_rc -eq $jobEvidence.root_rc -and
            $terminal.job_membership.consistent -and $jobEvidence.active_final -eq 0 -and
            $jobEvidence.stdout_eof -and $jobEvidence.stderr_eof)
        [void](Remaining $scope $quit 1)
        [void](Remaining $scope $scope.limit 1)
        Require ($jobEvidence.root_rc -eq 0 -and $jobEvidence.natural -and !$scope.expiry.Fired) 'Nonzero root or unnatural owned teardown.'
        $lines.Add('SOAK/1 EXIT')
        Complete-Text $out ($lines.ToArray())
        $errorLines=[string[]]@()
        if($hosted){$errorLines=[string[]]@($notice)}
        Complete-Text $err $errorLines
        if ($hosted) { Require (!(Test-Path -LiteralPath ([IO.Path]::GetDirectoryName($loadedHostPath)))) 'Owned extracted Host residue.' }
        Require ([Math]::Abs(([DateTime]::UtcNow-$roleWall).TotalMilliseconds-$scope.watch.ElapsedMilliseconds) -le 5000) 'Role elapsed clock disagreement.'
        $jobEvidence.stage='complete'
        [ordered]@{role=$label;engine=$(if($hosted){'hosted-interpreter'}else{'interpreter'});
            image_sha=$(if($hosted){$pin.player_sha}else{$pin.cli_sha});
            host_sha=$(if($hosted){$pin.host_sha}else{$null});archive_sha=$(if($hosted){$pin.archive_sha}else{$null});
            pid=$scope.proc.Id;start_filetime=$scope.born;traffic_ms=$traffic;quiet_before=$quietBefore;quiet_after=$quietAfter;
            drain=[ordered]@{requested_ms=($request-$base);drained_ms=$drainedAt;exited_ms=$exitAt;accepted_before=$accepted;
                remaining=0;worker_failures=0;last_echo_ok=$true;listener_closed=$true};
            job=[ordered]@{mode='BeforeExecution';pid=$scope.proc.Id;start_filetime=$scope.born;rc=$jobEvidence.root_rc;
                stdout_eof=$jobEvidence.stdout_eof;stderr_eof=$jobEvidence.stderr_eof;natural=$jobEvidence.natural;forced=$false;
                active_at_exit=$jobEvidence.active_at_exit;active_final=$jobEvidence.active_final;stdout_sha=(Log-Hash $out);stderr_sha=(Log-Hash $err)};
            samples=$roleRows.ToArray()}
    } catch {
        $jobEvidence.first=$_.Exception.Message
        throw
    } finally {
        foreach($peer in $client) { if ($peer) { $peer.Dispose() } }
        if($traceStream) { $traceStream.Dispose() }
        try {
            if ($scope.expiry) {
                $scope.expiry.Dispose()
                $jobEvidence.deadline_fired=$scope.expiry.Fired
                if ($scope.expiry.Fired) {
                    $jobEvidence.forced=$true
                    $jobEvidence.natural=$false
                    $jobEvidence.cleanup=$(if ($scope.expiry.StopError) { $scope.expiry.StopError } else { 'Owned absolute deadline expired.' })
                }
            }
            # Capture spontaneous exit before Stop can write its own exit code.
            # A deadline-fired record is never a spontaneous process exit.
            if ($jobEvidence.stage -cne 'complete' -and $null -ne $scope.proc) {
                $pre=Read-HeldCustody $scope
                $jobEvidence.pre_cleanup_custody=$pre
                if (!$jobEvidence.forced -and !$scope.release_requested -and (Same-HeldRoot $scope $pre) -and
                    $pre.native_wait_zero -eq 0 -and $null -ne $pre.native_exit_rc -and
                    $pre.managed_has_exited -eq $true -and $pre.managed_exit_rc -eq $pre.native_exit_rc) {
                    $jobEvidence.pre_cleanup_spontaneous_rc=$pre.native_exit_rc
                }
            }
            if ($scope.job.Active -ne 0) { $jobEvidence.forced=$true;$scope.job.Stop(5000) }
            if ($jobEvidence.forced -and $null -ne $scope.proc) {
                $post=Read-HeldCustody $scope
                $jobEvidence.forced_cleanup_custody=$post
                if ((Same-HeldRoot $scope $post) -and $post.native_wait_zero -eq 0 -and $null -ne $post.native_exit_rc -and
                    $post.managed_has_exited -eq $true -and $post.managed_exit_rc -eq $post.native_exit_rc) {
                    $jobEvidence.post_forced_cleanup_observed_rc=$post.native_exit_rc
                }
            }
            $jobEvidence.active_final=$scope.job.Active
            if ($scope.stdout -and $scope.stderr) {
                $cleanupPumps=[Threading.Tasks.Task[]]@($scope.stdout.Drain,$scope.stderr.Drain)
                try { [void][Threading.Tasks.Task]::WaitAll($cleanupPumps,5000) }
                finally {
                    $jobEvidence.stdout_eof=$cleanupPumps[0].IsCompletedSuccessfully
                    $jobEvidence.stderr_eof=$cleanupPumps[1].IsCompletedSuccessfully
                }
            }
        } catch { $jobEvidence.cleanup=$_.Exception.Message }
        finally {
            $scope.job.Dispose()
            if($scope.proc){$scope.proc.Dispose()}
            $jobEvidence['elapsed_ms']=$scope.watch.ElapsedMilliseconds
            foreach($file in $out,$err,$trace) {
                if (Test-Path -LiteralPath $file) { $jobEvidence[([IO.Path]::GetFileName($file)+'_sha')]=Log-Hash $file }
            }
            Json-New (Join-Path $iso 'job.json') $jobEvidence
        }
        if ($jobEvidence.cleanup -and !$jobEvidence.first) { throw "Owned cleanup failed: $($jobEvidence.cleanup)" }
    }
}

# New bank is claimed before creating either role. If a concurrent invocation
# passes the directory check, only the CreateNew request owner can proceed.
New-Dir $run
$period=if($Profile -ceq 'smoke-v1'){2000}else{60000}
$buckets=if($Profile -ceq 'qualification-v1'){4320}else{3}
$per=if($Profile -ceq 'qualification-v1'){600}else{4}
Json-New (Join-Path $run 'request.json') ([ordered]@{format='wang-windows-soak-observation/1';
    profile=$Profile;pin_sha=$ApprovedPinSha;driver_sha=$ApprovedDriverSha;commit=$pin.commit;tree=$pin.tree;
    fixture_sha=$pin.fixture_sha;cli_sha=$pin.cli_sha;player_sha=$pin.player_sha;host_sha=$pin.host_sha;
    archive_sha=$pin.archive_sha;clock='Stopwatch with UTC drift guard';period_ms=$period;per_bucket=$per;
    buckets=$buckets;send_window='literal loopback, one fixed in-flight 64-byte request';
    driver_support=$pin.driver_support;source_sha=$pin.source_sha})
try {
    $roles=@((Invoke-Role 1 $buckets $period $per),(Invoke-Role 2 $buckets $period $per))
    Require ($roles.Count -eq 2) 'Both genuine roles must finish.'
    Recheck
    if ($Profile -ceq 'smoke-v1') {
        # Different format and filename, no call to the qualification receipt validator.
        Json-New (Join-Path $run 'smoke-only.json') ([ordered]@{format='wang-windows-soak-smoke/1';
            qualification=$false;profile=$Profile;pin_sha=$ApprovedPinSha;commit=$pin.commit;tree=$pin.tree;
            fixture_sha=$pin.fixture_sha;bucket_ms=$period;roles=$roles})
    } else {
        $trusted=[ordered]@{profile=$Profile;commit=$pin.commit;tree=$pin.tree;fixture_sha=$pin.fixture_sha;
            cli_sha=$pin.cli_sha;player_sha=$pin.player_sha;host_sha=$pin.host_sha;archive_sha=$pin.archive_sha}
        $observed=[ordered]@{format='wang-windows-soak/1';fixture='windows-server-soak-v1';profile=$Profile;
            commit=$pin.commit;tree=$pin.tree;fixture_sha=$pin.fixture_sha;roles=$roles}
        $receiptPath=Join-Path $run 'observed.json'
        Json-New $receiptPath $observed
        $decision=Test-WangSoakReceipt (ConvertFrom-WangSoakReceipt ([IO.File]::ReadAllBytes($receiptPath))) $trusted
        Json-New (Join-Path $run 'thresholds.json') $decision
    }
    [ordered]@{result='Owned Windows fixture observation complete';profile=$Profile;path=$run;
        approved_release=$false}
} catch {
    Json-New (Join-Path $run 'failed.json') ([ordered]@{format='wang-windows-soak-observation-failure/1';
        profile=$Profile;error=$_.Exception.Message;candidate=$pin.commit;pin_sha=$ApprovedPinSha})
    throw
}
} finally {
    foreach($handleEntry in $held.Values) { $handleEntry.stream.Dispose() }
}
