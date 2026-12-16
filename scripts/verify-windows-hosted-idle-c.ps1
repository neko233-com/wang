#requires -Version 7.7
# Opt-in consumer of the single consolidated campaign's held producer outputs.
[CmdletBinding(PositionalBinding = $false)]
param(
    [Parameter(Mandatory)][string]$Plan,
    [Parameter(Mandatory)][ValidatePattern('\A[0-9A-F]{64}\z')][string]$PlanSha256,
    [Parameter(Mandatory)][string]$ScratchRoot
)
Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'
if (!$IsWindows -or [Runtime.InteropServices.RuntimeInformation]::ProcessArchitecture -ne 'X64') {
    throw 'Hosted idle C assay requires Win64.'
}
$lf = [string][char]10
$utf8 = [Text.UTF8Encoding]::new($false,$true)
Import-Module (Join-Path $PSScriptRoot 'lib/windows-job-evidence.psm1')

# Load only named tracked definitions, not either harness's entry point.
function Read-Definitions([string]$Leaf, [string[]]$Names) {
    $tokens=$null; $parseErrors=$null
    $ast=[Management.Automation.Language.Parser]::ParseFile((Join-Path $PSScriptRoot $Leaf),[ref]$tokens,[ref]$parseErrors)
    if (@($parseErrors).Count) { throw "Cannot parse tracked helper: $Leaf" }
    foreach ($name in $Names) {
        $defs=@($ast.EndBlock.Statements | Where-Object {
            $_ -is [Management.Automation.Language.FunctionDefinitionAst] -and $_.Name -ceq $name
        })
        if ($defs.Count -ne 1) { throw "Missing exact tracked helper: $name" }
        [scriptblock]::Create($defs[0].Extent.Text)
    }
}
foreach ($definition in (Read-Definitions 'verify-windows-resumable-tasks.ps1' @(
    'Initialize-ResumableJob','Get-ResumableLaunchMode','Launch','Stop-Child','Remaining-Ms','Complete'))) { . $definition }
foreach ($definition in (Read-Definitions 'verify-windows-focused-matrix.ps1' @(
    'Need','ExactKeys','ReadHeldJson','PlainDirectory','Initialize-FocusedScratch',
    'Get-FocusedScratchDecision','Complete-FocusedScratch'))) { . $definition }

$holds=[Collections.Generic.List[object]]::new()
function Hold([string]$Path,[string]$Sha,[long]$Cap,[switch]$ReadBytes) {
    $info=[IO.FileInfo]::new($Path)
    Need ($info.Exists -and $info.Length -gt 0 -and $info.Length -le $Cap) "Held input outside assay size bound: $Path"
    $owner=Open-WangHeldFile -Path $Path -Sha256 $Sha -ReadBytes:$ReadBytes
    $holds.Add($owner)
    Need ($owner.Length -gt 0 -and $owner.Length -le $Cap) "Measured input outside assay size bound: $Path"
    return $owner
}

$case=$null; $child=$null; $attempted=$false; $settled=$false
$scratch=$null; $result=$null; $originalError=$null
try {
    Need ((Get-ResumableLaunchMode) -ceq 'BeforeExecution' -and !('WangResumableJob' -as [type])) 'Clean before-execution Job support required'
    PlainDirectory $ScratchRoot
    $spec=ReadHeldJson (Hold $Plan $PlanSha256 8192 -ReadBytes)
    ExactKeys $spec @('schema','source','tree','producer','inputs') 'hosted idle C plan'
    # PowerShell comparisons can filter collections. Check scalar strings
    # before every untrusted identity comparison, regex or typed Hold call.
    Need ($spec.schema -is [string] -and $spec.source -is [string] -and $spec.tree -is [string] -and
        $spec.schema -ceq 'wang-hosted-idle-c-assay/1' -and
        $spec.source -cmatch '\A[0-9a-f]{40}\z' -and $spec.tree -cmatch '\A[0-9a-f]{40}\z') 'Expected exact source and tree'
    ExactKeys $spec.producer @('path','sha256') 'external grouped producer binding'
    Need ($spec.producer.path -is [string] -and $spec.producer.sha256 -is [string] -and
        $spec.producer.sha256 -cmatch '\A[0-9A-F]{64}\z') 'Expected scalar producer location and SHA-256'
    $producer=Hold $spec.producer.path $spec.producer.sha256 8192 -ReadBytes
    $binding=ReadHeldJson $producer
    ExactKeys $binding @('schema','source','tree','target','purpose','roles') 'producer binding'
    Need ($binding.schema -is [string] -and $binding.source -is [string] -and $binding.tree -is [string] -and
        $binding.target -is [string] -and $binding.purpose -is [string] -and
        $binding.schema -ceq 'wang-hosted-idle-c-producer-binding/1' -and
        $binding.source -ceq $spec.source -and $binding.tree -ceq $spec.tree -and
        $binding.target -ceq 'x86_64-pc-windows-msvc' -and
        $binding.purpose -ceq 'ordinary-nativeplugin-first-package-idle-update') 'Wrong external producer binding identity or intent'
    # This is a corroboration of the independently approved plan and held
    # bytes, not compiler attestation. The grouped producer must independently
    # establish C import-linking, PE/ABI role and both real build-lib outputs
    # before its binding can be approved. No ambient checkout is used as
    # proof that any binary was built from source.
    ExactKeys $spec.inputs @('consumer','host','first','second','c_source','first_source','second_source') 'input roster'
    $roles=[ordered]@{
        consumer=@('hosted-idle-c.exe',1048576); host=@('wang_host.dll',64MB);
        first=@('hosted_idle_a.wanglib',4096); second=@('hosted_idle_b.wanglib',4096);
        c_source=@('hosted_idle_c_smoke.c',8192);
        first_source=@('hosted_idle_a.wang',512); second_source=@('hosted_idle_b.wang',512)
    }
    $root=[IO.Path]::GetDirectoryName($PSScriptRoot)
    $fixture=Join-Path $root 'crates/wang-host/tests/fixtures'
    $files=[ordered]@{}
    $unique=[Collections.Generic.HashSet[string]]::new([StringComparer]::OrdinalIgnoreCase)
    Need ($unique.Add($Plan) -and $unique.Add($producer.Path)) 'Plan and external binding must be distinct'
    $intent=[ordered]@{
        consumer='msvc-c-session-consumer-pe'; host='wang-host-session-abi1-dll';
        first='ordinary-nativeplugin-package-a'; second='ordinary-nativeplugin-package-b';
        c_source='authored-c-consumer'; first_source='authored-wang-package-a'; second_source='authored-wang-package-b'
    }
    ExactKeys $binding.roles @($roles.Keys) 'producer role roster'
    foreach ($role in $roles.Keys) {
        $pin=$spec.inputs[$role]
        ExactKeys $pin @('path','sha256') $role
        Need ($pin.path -is [string] -and $pin.sha256 -is [string] -and
            $pin.sha256 -cmatch '\A[0-9A-F]{64}\z' -and $unique.Add($pin.path) -and
            [IO.Path]::GetFileName($pin.path) -ceq $roles[$role][0]) "Wrong held role: $role"
        if ($role.EndsWith('_source')) {
            Need ($pin.path -ceq (Join-Path $fixture $roles[$role][0])) "Untracked fixture source role: $role"
        }
        $bound=$binding.roles[$role]
        ExactKeys $bound @('kind','sha256') "external producer role $role"
        Need ($bound.kind -is [string] -and $bound.kind -ceq $intent[$role] -and
            $bound.sha256 -is [string] -and $bound.sha256 -ceq $pin.sha256) "Producer and independent plan role differ: $role"
        $files[$role]=Hold $pin.path $pin.sha256 $roles[$role][1]
    }
    $bin=[IO.Path]::GetDirectoryName($files.consumer.Path)
    Need ($files.host.Path -ceq (Join-Path $bin 'wang_host.dll')) 'Consumer must import the pinned sibling host DLL.'
    Need ($files.first.Sha256 -cne $files.second.Sha256) 'A/B archive bytes must differ.'

    Initialize-ResumableJob
    Initialize-FocusedScratch
    $local=Join-Path $ScratchRoot ('hosted-idle-c-' + [Guid]::NewGuid().ToString('N'))
    $case=[pscustomobject]@{ Local=$local; Scratch=$null }
    $case.Scratch=[WangFocusedScratch]::Create($local)
    $attempted=$true
    $child=Launch $files.consumer.Path @($files.first.Path,$files.second.Path,$files.host.Path) $local 20000 'hosted-idle-c' $files.consumer
    $result=Complete $child
    $settled=Get-FocusedScratchDecision $attempted $result.Receipt.active_final $true $result.Receipt.reaped
    Need ($result.Receipt.before_execution -and $settled -and $result.Receipt.stdout_eof -and
        $result.Receipt.stderr_eof -and $result.RawErr.Length -eq 0 -and
        $utf8.GetString($result.RawOut) -ceq ('hosted-idle-c/1 ticks=11,12,22' + $lf)) 'C game-loop consumer evidence mismatch'
} catch {
    $originalError=$_
} finally {
    try {
        if ($null -ne $child) {
            try { Stop-Child $child; $settled=Get-FocusedScratchDecision $attempted 0 $true $true }
            catch { $settled=$false; throw }
        }
    } finally {
        try {
            if ($null -ne $case) {
                if (!$attempted) { $settled=$true }
                $scratch=Complete-FocusedScratch $case $settled $false
                if ($scratch.status -cne 'removed_empty') { Write-Warning "Preserved scope: $($scratch.path) ($($scratch.status))" }
            }
        } finally {
            for ($i=$holds.Count-1; $i -ge 0; $i--) { $holds[$i].Stream.Dispose() }
        }
    }
}
if ($null -ne $originalError) { throw $originalError }
Need ($scratch.status -ceq 'removed_empty' -and $scratch.logical_bytes_after -eq 0) 'Owned empty C cwd did not retire.'
[ordered]@{
    schema='wang-hosted-idle-c-assay-result/1'; plan_sha256=$PlanSha256
    source=$spec.source; tree=$spec.tree; external_producer_binding_sha256=$producer.Sha256
    host_sha256=$files.host.Sha256; first_sha256=$files.first.Sha256; second_sha256=$files.second.Sha256
    job=$result.Receipt; scratch=$scratch
} | ConvertTo-Json -Depth 12 -Compress
