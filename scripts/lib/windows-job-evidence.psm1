#requires -Version 7.4
Set-StrictMode -Version Latest

# This module checks held evidence. It never starts, polls, closes, or
# terminates a process or Job. A caller must own the authenticated producer.
$utf8 = [Text.UTF8Encoding]::new($false, $true)
$receiptKeys = @(
    'schema', 'stage', 'pid', 'created_utc', 'image_sha256', 'before_execution',
    'exit', 'reaped', 'stdout_eof', 'stderr_eof', 'stdout_sha256', 'stderr_sha256',
    'active_at_exit', 'active_before_cleanup', 'active_final', 'forced', 'held_helper'
)

function Confirm-ExactSha([string]$Value) {
    if ($Value -cnotmatch '\A[0-9A-F]{64}\z') { throw 'Expected an exact uppercase SHA-256.' }
}

function Confirm-OrdinaryFile([string]$Path) {
    # Restrict this helper to a canonical local drive path. Isolation of the
    # parent directory remains the caller's responsibility.
    if ($Path -cnotmatch '\A[A-Za-z]:\\' -or $Path.IndexOf(':', 2) -ge 0 -or
        ![string]::Equals([IO.Path]::GetFullPath($Path), $Path, [StringComparison]::Ordinal)) {
        throw 'Expected a canonical local file path with no alternate stream.'
    }
    $item = [IO.FileInfo]::new($Path)
    if (!$item.Exists) { throw 'Held file is absent.' }
    while ($null -ne $item) {
        if ($item.Attributes.HasFlag([IO.FileAttributes]::ReparsePoint)) {
            throw 'Reparse points are not allowed in a held evidence path.'
        }
        $item = if ($item -is [IO.FileInfo]) { $item.Directory } else { $item.Parent }
    }
}

function Open-WangHeldFile {
    [CmdletBinding()]
    param(
        [Parameter(Mandatory)][string]$Path,
        [Parameter(Mandatory)][string]$Sha256,
        [switch]$ReadBytes
    )
    Confirm-ExactSha $Sha256
    Confirm-OrdinaryFile $Path
    $stream = [IO.File]::Open($Path, [IO.FileMode]::Open, [IO.FileAccess]::Read, [IO.FileShare]::Read)
    try {
        Confirm-OrdinaryFile $Path
        $length = $stream.Length
        $actual = [Convert]::ToHexString([Security.Cryptography.SHA256]::HashData($stream))
        if ($actual -cne $Sha256 -or $stream.Position -ne $length -or $stream.Length -ne $length) {
            throw 'Held bytes do not match their pinned length and digest.'
        }
        $stream.Position = 0
        $bytes = $null
        if ($ReadBytes) {
            if ($length -gt 262144) { throw 'Small evidence JSON exceeds the 256 KiB bound.' }
            $bytes = [byte[]]::new([int]$length)
            $stream.ReadExactly($bytes, 0, $bytes.Length)
            $stream.Position = 0
        }
        # Ownership transfers on return. Dispose the Stream in the caller's
        # finally block. Do not reopen by pathname to parse these bytes.
        [pscustomobject]@{ Path = $Path; Length = $length; Sha256 = $actual; Stream = $stream; Bytes = $bytes }
        $stream = $null
    } finally {
        if ($null -ne $stream) { $stream.Dispose() }
    }
}

function Read-ExactObject([Text.Json.JsonElement]$Element, [string[]]$Keys) {
    if ($Element.ValueKind -ne [Text.Json.JsonValueKind]::Object) { throw 'Expected a JSON object.' }
    $allowed = [Collections.Generic.HashSet[string]]::new($Keys, [StringComparer]::Ordinal)
    $seen = [Collections.Generic.Dictionary[string, Text.Json.JsonElement]]::new([StringComparer]::Ordinal)
    foreach ($member in $Element.EnumerateObject()) {
        # Exact key spelling also refuses aliases such as "PID". Detect
        # duplicates after JSON unescaping, not by looking at raw text.
        if (!$allowed.Contains($member.Name) -or !$seen.TryAdd($member.Name, $member.Value)) {
            throw 'Unknown or duplicate ordinal evidence key.'
        }
    }
    if ($seen.Count -ne $Keys.Length) { throw 'Missing required evidence key.' }
    return ,$seen
}

function Read-String([Text.Json.JsonElement]$Element) {
    if ($Element.ValueKind -ne [Text.Json.JsonValueKind]::String) { throw 'Expected a JSON string.' }
    return $Element.GetString()
}

function Read-Bool([Text.Json.JsonElement]$Element) {
    if ($Element.ValueKind -notin [Text.Json.JsonValueKind]::True, [Text.Json.JsonValueKind]::False) {
        throw 'Expected a JSON boolean, not a scalar or string.'
    }
    return $Element.GetBoolean()
}

function Read-Int([Text.Json.JsonElement]$Element, [int]$Minimum = [int]::MinValue) {
    $value = 0
    if ($Element.ValueKind -ne [Text.Json.JsonValueKind]::Number -or
        !$Element.TryGetInt32([ref]$value) -or $value -lt $Minimum) {
        throw 'Expected an in-range JSON integer.'
    }
    return $value
}

function Read-UtcString([Text.Json.JsonElement]$Element) {
    # Equivalent to DateKind String for this field on PowerShell 7.4 as
    # well: JsonDocument does not turn ISO text into a DateTime.
    $text = Read-String $Element
    if ($text -cnotmatch '\A[0-9]{4}-[0-9]{2}-[0-9]{2}T[0-9]{2}:[0-9]{2}:[0-9]{2}\.[0-9]{7}Z\z') {
        throw 'Expected an exact seven-fraction UTC identity string.'
    }
    $date = [DateTimeOffset]::MinValue
    if (![DateTimeOffset]::TryParseExact($text, "yyyy-MM-dd'T'HH:mm:ss.fffffff'Z'",
            [Globalization.CultureInfo]::InvariantCulture, [Globalization.DateTimeStyles]::AssumeUniversal, [ref]$date)) {
        throw 'Invalid UTC calendar value.'
    }
    return $text
}

function Read-WangJobEvidence {
    [CmdletBinding()]
    param(
        [Parameter(Mandatory)][byte[]]$Bytes,
        [Parameter(Mandatory)][string]$ExpectedStage,
        [Parameter(Mandatory)][string]$ExpectedImageSha256,
        [Parameter(Mandatory)][int]$ExpectedExit,
        [ValidateRange(1, [int]::MaxValue)][int]$KnownHelperPid,
        [string]$KnownHelperCreatedUtc,
        [string]$KnownHelperImageSha256
    )
    if ($Bytes.Length -lt 2 -or $Bytes.Length -gt 262144 -or $ExpectedStage -cnotmatch '\A[A-Za-z0-9][A-Za-z0-9._-]{0,63}\z') {
        throw 'Expected bounded UTF-8 job evidence and an exact ASCII stage.'
    }
    if ($Bytes.Length -ge 3 -and $Bytes[0] -eq 0xEF -and $Bytes[1] -eq 0xBB -and $Bytes[2] -eq 0xBF) {
        throw 'BOM is not allowed in job evidence.'
    }
    Confirm-ExactSha $ExpectedImageSha256
    $helperKeys = @('KnownHelperPid', 'KnownHelperCreatedUtc', 'KnownHelperImageSha256')
    $provided = 0
    foreach ($key in $helperKeys) { if ($PSBoundParameters.ContainsKey($key)) { $provided += 1 } }
    if ($provided -eq 3) { Confirm-ExactSha $KnownHelperImageSha256 }
    elseif ($provided -ne 0) { throw 'Known-helper identity must be supplied as a complete independent pin.' }

    $options = [Text.Json.JsonDocumentOptions]::new()
    $options.MaxDepth = 8
    $doc = [Text.Json.JsonDocument]::Parse($utf8.GetString($Bytes), $options)
    try {
        $r = Read-ExactObject $doc.RootElement $receiptKeys
        $stage = Read-String $r['stage']
        $pidValue = Read-Int $r['pid'] 1
        $created = Read-UtcString $r['created_utc']
        $image = Read-String $r['image_sha256']
        $out = Read-String $r['stdout_sha256']
        $err = Read-String $r['stderr_sha256']
        Confirm-ExactSha $image
        Confirm-ExactSha $out
        Confirm-ExactSha $err
        $exit = Read-Int $r['exit']
        $activeAtExit = Read-Int $r['active_at_exit'] 0
        $beforeCleanup = Read-Int $r['active_before_cleanup'] 0
        $activeFinal = Read-Int $r['active_final'] 0
        $admitted = Read-Bool $r['before_execution']
        $reaped = Read-Bool $r['reaped']
        $outEof = Read-Bool $r['stdout_eof']
        $errEof = Read-Bool $r['stderr_eof']
        $forced = Read-Bool $r['forced']
        if (![string]::Equals((Read-String $r['schema']), 'wang-windows-job-evidence/1', [StringComparison]::Ordinal) -or
            ![string]::Equals($stage, $ExpectedStage, [StringComparison]::Ordinal) -or
            $image -cne $ExpectedImageSha256 -or $exit -ne $ExpectedExit -or !$admitted -or !$reaped -or
            !$outEof -or !$errEof -or $forced) {
            throw 'Job did not meet the approved root, exit, streams, or custody.'
        }

        $helper = $null
        if ($r['held_helper'].ValueKind -eq [Text.Json.JsonValueKind]::Null) {
            if ($beforeCleanup -ne 0 -or $activeFinal -ne 0) { throw 'Unaccounted residual Job members.' }
            $classification = 'Natural'
        } else {
            $h = Read-ExactObject $r['held_helper'] @('pid', 'created_utc', 'image_sha256', 'same_job')
            $helperPid = Read-Int $h['pid'] 1
            $helperUtc = Read-UtcString $h['created_utc']
            $helperImage = Read-String $h['image_sha256']
            $sameJob = Read-Bool $h['same_job']
            Confirm-ExactSha $helperImage
            if ($provided -ne 3 -or !$sameJob -or $helperPid -eq $pidValue -or
                $activeAtExit -ne 1 -or $beforeCleanup -ne 1 -or $activeFinal -ne 1 -or
                $helperPid -ne $KnownHelperPid -or ![string]::Equals($helperUtc, $KnownHelperCreatedUtc, [StringComparison]::Ordinal) -or
                $helperImage -cne $KnownHelperImageSha256) {
                throw 'Not the one independently pinned, still-held helper.'
            }
            $classification = 'HeldKnownHelper'
            $helper = [pscustomobject]@{ Pid = $helperPid; CreatedUtc = $helperUtc; ImageSha256 = $helperImage }
        }
        # HeldKnownHelper is an unresolved liability, never a green result
        # or permission to stop a process. Do not relabel it after cleanup.
        [pscustomobject]@{
            Classification = $classification; Stage = $stage; Pid = $pidValue; CreatedUtc = $created
            ImageSha256 = $image; Exit = $exit; StdoutSha256 = $out; StderrSha256 = $err
            ActiveAtExit = $activeAtExit; ActiveFinal = $activeFinal; HeldHelper = $helper
        }
    } finally { $doc.Dispose() }
}

Export-ModuleMember -Function Open-WangHeldFile, Read-WangJobEvidence
