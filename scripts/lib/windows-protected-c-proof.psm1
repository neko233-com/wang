#Requires -Version 7.7
Set-StrictMode -Version Latest

# Prepared fixed-role test continuation only. No selection/compilation of
# a producer, Cap1 helper, SDK, or consumer occurs in this module.
function Assert-WangProtectedProof([bool]$Condition) {
    if (!$Condition) { throw 'Protected C proof assurance failed.' }
}

function Get-WangProtectedSha([byte[]]$Bytes) {
    [Convert]::ToHexString([Security.Cryptography.SHA256]::HashData($Bytes))
}

function Confirm-WangProtectedRoles($Held, $Approved, [string]$Root) {
    $caps = [ordered]@{pwsh=16MB;consumer=1MB;embed=64MB;header=16KB;import=2MB;producer=64MB}
    $keys = @($caps.Keys)
    foreach ($map in @($Held,$Approved)) {
        Assert-WangProtectedProof ($map.Count -eq $keys.Count)
        foreach ($key in $map.Keys) {
            Assert-WangProtectedProof ($key -is [string] -and $key -cin $keys)
        }
    }
    foreach ($key in $keys) {
        $role = $Held[$key]
        $sha = $Approved[$key]
        Assert-WangProtectedProof ($sha -is [string] -and $sha -cmatch '\A[0-9A-F]{64}\z' -and
            $role.Path -is [string] -and $role.Sha256 -ceq $sha -and
            $role.Stream -is [IO.FileStream] -and $role.Stream.CanRead -and !$role.Stream.CanWrite -and
            $role.Stream.Name -ceq $role.Path -and $role.Length -gt 0 -and $role.Length -le $caps[$key] -and
            $role.Stream.Length -eq $role.Length)
        # Recheck the exact already held object, not a reopened pathname.
        $saved = $role.Stream.Position
        try {
            $role.Stream.Position = 0
            $actual = [Convert]::ToHexString([Security.Cryptography.SHA256]::HashData($role.Stream))
            Assert-WangProtectedProof ($actual -ceq $sha -and $role.Stream.Position -eq $role.Length -and
                $role.Stream.Length -eq $role.Length)
        } finally { $role.Stream.Position = $saved }
    }
    $bin = Join-Path $Root 'bin'
    Assert-WangProtectedProof ($Held.pwsh.Path -ceq [Environment]::ProcessPath -and
        [IO.Path]::GetFileName($Held.pwsh.Path) -ceq 'pwsh.exe' -and
        $Held.consumer.Path -ceq (Join-Path $bin 'protected-app-session-v1.exe') -and
        $Held.embed.Path -ceq (Join-Path $bin 'wang_embed.dll') -and
        [IO.Path]::GetFileName($Held.header.Path) -ceq 'wang_protected_app.h' -and
        [IO.Path]::GetFileName($Held.import.Path) -ceq 'wang_embed.dll.lib' -and
        [IO.Path]::GetFileName($Held.producer.Path) -cmatch '\Awang_core-[0-9a-f]{16}\.exe\z')
}

function Read-WangProtectedInputs([byte[]]$ProducerOutput) {
    Assert-WangProtectedProof ($ProducerOutput.Length -gt 0 -and $ProducerOutput.Length -le 8192)
    $text = [Text.UTF8Encoding]::new($false,$true).GetString($ProducerOutput)
    $lf = [string][char]10
    $cr = [string][char]13
    $text = $text.Replace($cr + $lf,$lf)
    Assert-WangProtectedProof (!$text.Contains($cr) -and $text.EndsWith($lf,[StringComparison]::Ordinal))
    $labels = @('profile','public','credential','fixture_secret','binding','a_pin','b_pin','a','b')
    $found = [Collections.Generic.List[string]]::new(9)
    $exact = [regex]::new('\AWANG_PROTECTED_C_INPUT/1 ([a-z_]+)=([0-9a-f]+)\z')
    foreach ($line in $text.Split([char]10)) {
        # Every producer marker must match in full. The separately admitted
        # terse libtest banner and summary are not payload lines.
        if (!$line.Contains('WANG_PROTECTED_C_INPUT',[StringComparison]::Ordinal)) { continue }
        $m = $exact.Match($line)
        Assert-WangProtectedProof ($m.Success -and $found.Count -lt 9 -and $m.Groups[1].Value -ceq $labels[$found.Count])
        $hex = $m.Groups[2].Value
        if ($found.Count -lt 7) { Assert-WangProtectedProof ($hex.Length -eq 64) }
        else { Assert-WangProtectedProof ($hex.Length -gt 0 -and $hex.Length -le 4000 -and $hex.Length % 2 -eq 0) }
        $found.Add($hex)
    }
    Assert-WangProtectedProof ($found.Count -eq 9 -and $found[5] -cne $found[6])
    for ($n = 0; $n -lt 2; $n++) {
        [byte[]]$wire = [Convert]::FromHexString($found[7 + $n])
        try {
            Assert-WangProtectedProof ((Get-WangProtectedSha $wire).ToLowerInvariant() -ceq $found[5 + $n])
        } finally { [Array]::Clear($wire) }
    }
    [byte[]]$data = [Text.Encoding]::ASCII.GetBytes([string]::Join($lf,$found) + $lf)
    Assert-WangProtectedProof ($data.Length -gt 0 -and $data.Length + 225 -lt 9KB)
    return ,$data
}

function Confirm-WangProtectedCase($Anchor) {
    $same = $Anchor.HoldSame()
    try { Assert-WangProtectedProof ($same.Identity -ceq $Anchor.Identity -and $same.Path -ceq $Anchor.Path) }
    finally { $same.Dispose() }
}

function New-WangProtectedInput([string]$Root, $Scope, [byte[]]$Frame) {
    # Exclusive CreateNew + no shares; don't issue a launch ticket until
    # the complete LF frame is flushed and independently held by identity.
    $leaf = if ($Scope.resume) { 'resume.stdin.hex' } else { 'transition.stdin.hex' }
    $Scope.length = $Frame.Length
    $Scope.sha = Get-WangProtectedSha $Frame
    $writer = [IO.File]::Open((Join-Path $Root $leaf),[IO.FileMode]::CreateNew,
        [IO.FileAccess]::ReadWrite,[IO.FileShare]::None)
    $Scope.created = $true
    try {
        $writer.Write($Frame,0,$Frame.Length)
        $writer.Flush($true)
        $Scope.identity = [WangResumableJob]::IdentifyCreatedProtectedCInput(
            $Root,$Scope.resume,$writer,$Scope.sha,$Scope.length)
        Assert-WangProtectedProof ($Scope.identity -cmatch '\A[0-9A-F]{8}:[0-9A-F]{16}\z')
    } finally { $writer.Dispose() }
}

function Confirm-WangProtectedResult($Result, $Scope, [string]$ExpectedImage) {
    Assert-WangProtectedProof ($Result -is [WangResumableJob+ProtectedCResult] -and
        $Result.Role -ceq $Scope.phase -and $Result.Pid -gt 0 -and $Result.Exit -eq 0 -and
        $Result.Natural -and $Result.BeforeExecution -and $Result.Reaped -and
        $Result.ActiveAtExit -in @(0,1) -and $Result.ActiveFinal -eq 0 -and
        $Result.StdoutEof -and $Result.StderrEof -and $Result.StderrSha256 -ceq
            'E3B0C44298FC1C149AFBF4C8996FB92427AE41E4649B934CA495991B7852B855' -and
        $Result.CreatedUtc -cmatch '\A[0-9]{4}-[0-9]{2}-[0-9]{2}T[0-9]{2}:[0-9]{2}:[0-9]{2}\.[0-9]{7}Z\z' -and
        $Result.ImageSha256 -ceq $ExpectedImage -and $Result.InputIdentity -ceq $Scope.identity -and
        $Result.InputSha256 -ceq $Scope.sha -and $Result.InputBytes -eq $Scope.length -and
        $Result.ImageIdentity -cmatch '\A[0-9A-F]{8}:[0-9A-F]{16}\z' -and
        $Result.DllIdentity -cmatch '\A[0-9A-F]{8}:[0-9A-F]{16}\z' -and
        $Result.TransitionRecord -is [byte[]])
    $mark = if ($Scope.resume) {
        Assert-WangProtectedProof ($Result.TransitionRecord.Length -eq 0)
        'WANG_PROTECTED_C_REOPEN/1 sequence=42 cold=905'
    } else {
        Assert-WangProtectedProof ($Result.TransitionRecord.Length -eq 112)
        'WANG_PROTECTED_C_TRANSITION/1 A=42 B=47 record=' +
            [Convert]::ToHexString($Result.TransitionRecord).ToLowerInvariant()
    }
    # Independently reconstruct both possible exact raw marker line endings.
    # No raw stdout, marker text, or record bytes enter the proof receipt.
    $lf = Get-WangProtectedSha ([Text.Encoding]::ASCII.GetBytes($mark + [char]10))
    $crlf = Get-WangProtectedSha ([Text.Encoding]::ASCII.GetBytes($mark + [char]13 + [char]10))
    Assert-WangProtectedProof ($Result.StdoutSha256 -cin @($lf,$crlf))
    return [DateTimeOffset]::ParseExact($Result.CreatedUtc,"yyyy-MM-dd'T'HH:mm:ss.fffffff'Z'",
        [Globalization.CultureInfo]::InvariantCulture,[Globalization.DateTimeStyles]::AssumeUniversal)
}

function Get-WangProtectedReceipt($Result) {
    [ordered]@{
        stage=$Result.Role; pid=$Result.Pid; created_utc=$Result.CreatedUtc
        image_sha256=$Result.ImageSha256; image_identity=$Result.ImageIdentity; dll_identity=$Result.DllIdentity
        exit=$Result.Exit; before_execution=$Result.BeforeExecution; reaped=$Result.Reaped
        stdout_eof=$Result.StdoutEof; stderr_eof=$Result.StderrEof; stdout_sha256=$Result.StdoutSha256
        stderr_sha256=$Result.StderrSha256; active_at_exit=$Result.ActiveAtExit; active_final=$Result.ActiveFinal
        forced=$false; input_identity=$Result.InputIdentity; input_bytes=$Result.InputBytes
        input_sha256=$Result.InputSha256
    }
}

function Invoke-WangPreparedProtectedCProof {
    [CmdletBinding(PositionalBinding=$false)]
    param(
        [Parameter(Mandatory)]$CaseOwner,
        [Parameter(Mandatory)][string]$WindowsDirectory,
        [Parameter(Mandatory)][string]$Source,
        [Parameter(Mandatory)][string]$Tree,
        [Parameter(Mandatory)][Collections.IDictionary]$ApprovedSha256,
        [Parameter(Mandatory)][Collections.IDictionary]$HeldRoles,
        [Parameter(Mandatory)][byte[]]$ProducerJobReceipt,
        [Parameter(Mandatory)][byte[]]$ProducerStdout,
        [Parameter(Mandatory)][AllowEmptyCollection()][byte[]]$ProducerStderr
    )
    # The outer owner has an independent exact source/tree/build-role binding
    # and already loaded only pinned helpers in its dedicated runtime.
    $ErrorActionPreference = 'Stop'
    $stage = 'preflight'
    $anchor = $null
    $caseRoot = $null
    $part1 = $null
    $part2 = $null
    $first = $null
    $recordSha256 = $null
    $p1 = [ordered]@{phase='transition';resume=$false;created=$false;identity=$null;sha=$null;length=0;retirement='not_created'}
    $p2 = [ordered]@{phase='resume';resume=$true;created=$false;identity=$null;sha=$null;length=0;retirement='not_created'}
    $receipts = @()
    try {
        Assert-WangProtectedProof ($IsWindows -and $PSVersionTable.PSVersion.Major -eq 7 -and
            $PSVersionTable.PSVersion.Minor -eq 7 -and [Environment]::Version.Major -eq 11 -and
            [Runtime.InteropServices.RuntimeInformation]::ProcessArchitecture -eq [Runtime.InteropServices.Architecture]::X64 -and
            $CaseOwner -is [WangFocusedScratch] -and $Source -cmatch '\A[0-9a-f]{40}\z' -and
            $Tree -cmatch '\A[0-9a-f]{40}\z')
        Assert-WangProtectedProof ([string]::Equals($WindowsDirectory,
            [IO.Path]::GetDirectoryName([Environment]::SystemDirectory),[StringComparison]::OrdinalIgnoreCase))
        $anchor = $CaseOwner.HoldSame()
        Assert-WangProtectedProof ($anchor.Path -ceq $CaseOwner.Path -and $anchor.Identity -ceq $CaseOwner.Identity)
        $caseRoot = $anchor.Path
        Confirm-WangProtectedRoles $HeldRoles $ApprovedSha256 $caseRoot
        $proofArgs = @{
            Bytes=$ProducerJobReceipt; ExpectedStage='protected-c-fixture-producer'
            ExpectedImageSha256=$ApprovedSha256.producer; ExpectedExit=0
        }
        $producer = WangProtectedPinnedEvidence\Read-WangJobEvidence @proofArgs
        Assert-WangProtectedProof ($producer.Classification -ceq 'Natural' -and
            $ProducerStdout.Length -le 8192 -and $ProducerStderr.Length -eq 0 -and
            $producer.StdoutSha256 -ceq (Get-WangProtectedSha $ProducerStdout) -and
            $producer.StderrSha256 -ceq (Get-WangProtectedSha $ProducerStderr))
        $part1 = Read-WangProtectedInputs $ProducerStdout

        $stage = 'transition'
        Confirm-WangProtectedCase $anchor
        New-WangProtectedInput $caseRoot $p1 $part1
        $first = [WangResumableJob]::RunPreparedProtectedCFixture($caseRoot,$WindowsDirectory,$false,
            $ApprovedSha256.consumer,$ApprovedSha256.embed,$p1.sha,$p1.length,$p1.identity)
        $utc1 = Confirm-WangProtectedResult $first $p1 $ApprovedSha256.consumer
        $receipts += Get-WangProtectedReceipt $first
        $recordSha256 = Get-WangProtectedSha $first.TransitionRecord
        [byte[]]$tenth = [Text.Encoding]::ASCII.GetBytes(
            [Convert]::ToHexString($first.TransitionRecord).ToLowerInvariant() + [char]10)
        try {
            Assert-WangProtectedProof ($tenth.Length -eq 225)
            $part2 = [byte[]]::new($part1.Length + $tenth.Length)
            [Array]::Copy($part1,0,$part2,0,$part1.Length)
            [Array]::Copy($tenth,0,$part2,$part1.Length,$tenth.Length)
        } finally { [Array]::Clear($tenth) }

        $stage = 'resume'
        Confirm-WangProtectedCase $anchor
        New-WangProtectedInput $caseRoot $p2 $part2
        $second = [WangResumableJob]::RunPreparedProtectedCFixture($caseRoot,$WindowsDirectory,$true,
            $ApprovedSha256.consumer,$ApprovedSha256.embed,$p2.sha,$p2.length,$p2.identity)
        $utc2 = Confirm-WangProtectedResult $second $p2 $ApprovedSha256.consumer
        Assert-WangProtectedProof ($second.Pid -ne $first.Pid -and $utc2 -gt $utc1 -and
            $second.ImageIdentity -ceq $first.ImageIdentity -and $second.DllIdentity -ceq $first.DllIdentity -and
            $second.InputIdentity -cne $first.InputIdentity)
        $receipts += Get-WangProtectedReceipt $second
        $stage = 'complete'
    } catch {
        # Only a typed fixed-stage failure leaves the scope, no raw producer,
        # record, child output or native exception text and no retry.
    } finally {
        foreach ($scope in @($p2,$p1)) {
            if (!$scope.created) { continue }
            $scope.retirement = 'retained'
            try {
                if ($scope.identity -cmatch '\A[0-9A-F]{8}:[0-9A-F]{16}\z') {
                    Confirm-WangProtectedCase $anchor
                    $status = [WangResumableJob]::RetirePreparedProtectedCInput(
                        $caseRoot,$scope.resume,$scope.identity,$scope.sha,$scope.length)
                    if ($status -cin @('removed','absent')) { $scope.retirement = $status }
                }
            } catch { $scope.retirement = 'retained' }
        }
        if ($null -ne $first -and $first.TransitionRecord -is [byte[]]) { [Array]::Clear($first.TransitionRecord) }
        if ($null -ne $part2) { [Array]::Clear($part2) }
        if ($null -ne $part1) { [Array]::Clear($part1) }
        if ($null -ne $anchor) { $anchor.Dispose() }
    }
    $clean = $p1.retirement -cin @('removed','absent') -and $p2.retirement -cin @('removed','absent')
    [pscustomobject][ordered]@{
        schema='wang-protected-c-fixture-proof/1'; ok=($stage -ceq 'complete' -and $clean)
        stage=$stage; jobs=$receipts
        source=if ($Source -cmatch '\A[0-9a-f]{40}\z') { $Source } else { $null }
        tree=if ($Tree -cmatch '\A[0-9a-f]{40}\z') { $Tree } else { $null }
        enrolled_record_sha256=$recordSha256
        input_retirement=[ordered]@{transition=$p1.retirement;resume=$p2.retirement}
    }
}

Export-ModuleMember -Function Invoke-WangPreparedProtectedCProof
