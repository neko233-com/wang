#requires -Version 7.4
# Pure in-memory metadata tests. No child, Job, filesystem fixture or network.
$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest
$modulePath = Join-Path $PSScriptRoot '../lib/windows-job-evidence.psm1'
Import-Module $modulePath -Force

$utf8 = [Text.UTF8Encoding]::new($false, $true)
$pin = 'A' * 64
$helperPin = 'B' * 64
$ticks = '2026-12-15T22:47:17.0696987Z'
$helperTicks = '2026-12-15T22:47:16.0696986Z'
$natural = @'
{"schema":"wang-windows-job-evidence/1","stage":"source-vm","pid":41,"created_utc":"2026-12-15T22:47:17.0696987Z","image_sha256":"%%PIN%%","before_execution":true,"exit":37,"reaped":true,"stdout_eof":true,"stderr_eof":true,"stdout_sha256":"%%PIN%%","stderr_sha256":"%%PIN%%","active_at_exit":1,"active_before_cleanup":0,"active_final":0,"forced":false,"held_helper":null}
'@
$natural = $natural.Replace('%%PIN%%', $pin)

function Read-One([string]$Text, [hashtable]$Helper = @{}) {
    Read-WangJobEvidence -Bytes ($utf8.GetBytes($Text)) -ExpectedStage 'source-vm' -ExpectedImageSha256 $pin -ExpectedExit 37 @Helper
}
function Expect-Rejection([scriptblock]$Attempt, [string]$Name) {
    try { $null = & $Attempt } catch { return }
    throw "Expected rejection: $Name"
}

$ok = Read-One $natural
if ($ok.Classification -cne 'Natural' -or $ok.Pid -ne 41 -or $ok.Exit -ne 37 -or
    $ok.CreatedUtc -isnot [string] -or $ok.CreatedUtc -cne $ticks -or $ok.ActiveAtExit -ne 1 -or
    $ok.ActiveFinal -ne 0 -or $null -ne $ok.HeldHelper) {
    throw 'Natural result or timestamp string changed.'
}

$mutations = [ordered]@{
    duplicate = @('"pid":41', '"pid":41,"pid":41')
    missing_name = @('"pid":41,', '')
    unescaped_duplicate = @('"pid":41', '"pid":41,"p\u0069d":41')
    case_shadow = @('"pid":41', '"pid":41,"PID":41')
    unknown_name = @('"pid":41', '"pid":41,"note":"anything"')
    coerced_bool = @('"stdout_eof":true', '"stdout_eof":"true"')
    numeric_bool = @('"stderr_eof":true', '"stderr_eof":1')
    bad_pid_type = @('"pid":41', '"pid":"41"')
    bad_fractional_pid = @('"pid":41', '"pid":41.5')
    bad_exit_type = @('"exit":37', '"exit":"37"')
    wrong_exit = @('"exit":37', '"exit":0')
    false_enrollment = @('"before_execution":true', '"before_execution":false')
    false_eof = @('"stderr_eof":true', '"stderr_eof":false')
    false_reaped = @('"reaped":true', '"reaped":false')
    forced_not_natural = @('"forced":false', '"forced":true')
    timestamp_offset = @('0696987Z', '0696987+00:00')
    timestamp_bad_calendar = @('2026-12-15', '2026-02-30')
    zero_width_key = @('"pid":41', '"p\u200Bid":41')
    zero_width_stage = @('source-vm', 'source-\u200Bvm')
    nonascii_stage = @('source-vm', 'source-vｍ')
    case_stage = @('source-vm', 'Source-vm')
    nonnatural_residual = @('"active_final":0', '"active_final":1')
    lower_digest = @($pin, $pin.ToLowerInvariant())
}
foreach ($name in $mutations.Keys) {
    $row = $mutations[$name]
    if (!$natural.Contains($row[0], [StringComparison]::Ordinal)) { throw "Inactive fixture $name" }
    Expect-Rejection { Read-One ($natural.Replace($row[0], $row[1], [StringComparison]::Ordinal)) } $name
}
Expect-Rejection { Read-One ($natural.TrimEnd('}')) } 'unclosed JSON'
Expect-Rejection { Read-One ($natural + $natural) } 'second top-level JSON'
$invalidUtf8 = [byte[]](@([byte]0xFF) + $utf8.GetBytes($natural))
$bom = [byte[]](@([byte]0xEF,[byte]0xBB,[byte]0xBF) + $utf8.GetBytes($natural))
foreach ($badBytes in $invalidUtf8, $bom) {
    Expect-Rejection {
        Read-WangJobEvidence -Bytes $badBytes -ExpectedStage 'source-vm' -ExpectedImageSha256 $pin -ExpectedExit 37
    } 'invalid UTF-8 or forbidden BOM'
}

$helper = @{ KnownHelperPid = 42; KnownHelperCreatedUtc = $helperTicks; KnownHelperImageSha256 = $helperPin }
$held = $natural.Replace('"active_before_cleanup":0,"active_final":0', '"active_before_cleanup":1,"active_final":1')
$held = $held.Replace('"held_helper":null',
    ('"held_helper":{"pid":42,"created_utc":"' + $helperTicks + '","image_sha256":"' + $helperPin + '","same_job":true}'))
$h = Read-One $held $helper
if ($h.Classification -cne 'HeldKnownHelper' -or $h.ActiveFinal -ne 1 -or $h.HeldHelper.Pid -ne 42 -or
    $h.HeldHelper.CreatedUtc -cne $helperTicks -or $h.HeldHelper.ImageSha256 -cne $helperPin) {
    throw 'Held helper must remain held, with its exact pinned identity.'
}
Expect-Rejection { Read-One $held } 'self-authorizing helper'
Expect-Rejection { Read-One $held @{ KnownHelperPid = 42 } } 'incomplete independent helper identity'
Expect-Rejection { Read-One ($held.Replace($helperTicks, $ticks)) $helper } 'reused PID with wrong UTC'
Expect-Rejection { Read-One ($held.Replace($helperPin, $pin)) $helper } 'same PID with a different image'
Expect-Rejection { Read-One ($held.Replace('"same_job":true', '"same_job":false')) $helper } 'foreign Job helper'
Expect-Rejection { Read-One ($held.Replace('"active_at_exit":1', '"active_at_exit":2')) $helper } 'multiple Job members'
Expect-Rejection { Read-One ($held.Replace('"active_final":1', '"active_final":0')) $helper } 'post-cleanup metadata cannot relabel held'

'Windows Job evidence metadata: passed'
