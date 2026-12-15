#requires -Version 7.5
# Pure synthetic receipts: this must never start a process or read a clock.
$ErrorActionPreference='Stop'
. (Join-Path $PSScriptRoot '../scripts/windows-soak-evidence.ps1')

function Check($Condition, $Label) {
    if (!$Condition) { throw "Assertion failed: $Label" }
}

function Reject([scriptblock]$Case, [string]$Reason) {
    try { $null = & $Case } catch {
        Check ($_.Exception.Message -ceq "WANG_SOAK_$Reason") "expected $Reason, got $_"
        return
    }
    throw "Unexpected synthetic acceptance: $Reason"
}

function JsonRoundTrip($Value) {
    ConvertFrom-WangSoakReceipt ([Text.UTF8Encoding]::new($false,$true).GetBytes(
        ($Value | ConvertTo-Json -Depth 10 -Compress)))
}

$pin = [ordered]@{profile='trial-v1';commit='a'*40;tree='b'*40;fixture_sha='C'*64;
    cli_sha='D'*64;player_sha='E'*64;host_sha='F'*64;archive_sha='A'*64}
$sampleHash='B'*64
function New-Role([bool]$Hosted) {
    $pidValue=41; $start=88000L
    if ($Hosted) { $pidValue=42; $start=99000L }
    $m=@(foreach ($i in 1..3) {
        [ordered]@{minute=$i;elapsed_ms=$i*60000;pid=$pidValue;start_filetime=$start;
            rss_bytes=@(99,100,110)[$i-1];handles=14;threads=6;sent=4;echoed=4;faults=0;
            first_seq=($i-1)*4+1;last_seq=$i*4;sent_sha=$sampleHash;echo_sha=$sampleHash;
            p50_us=124;p95_us=190;p99_us=240}
    })
    [ordered]@{
        role=$(if ($Hosted) {'native-player-hosted-abi2'} else {'source-vm'})
        engine=$(if ($Hosted) {'hosted-interpreter'} else {'interpreter'})
        image_sha=$(if ($Hosted) {$pin.player_sha} else {$pin.cli_sha})
        host_sha=$(if ($Hosted) {$pin.host_sha} else {$null})
        archive_sha=$(if ($Hosted) {$pin.archive_sha} else {$null})
        pid=$pidValue;start_filetime=$start;traffic_ms=180000
        quiet_before=@{connections=0;handles=14;threads=6};quiet_after=@{connections=0;handles=13;threads=5}
        drain=@{requested_ms=180030;drained_ms=180800;exited_ms=181001;accepted_before=1;
            remaining=0;worker_failures=0;last_echo_ok=$true;listener_closed=$true}
        job=@{mode='BeforeExecution';pid=$pidValue;start_filetime=$start;rc=0;stdout_eof=$true;stderr_eof=$true;
            natural=$true;forced=$false;active_at_exit=0;active_final=0;stdout_sha=$sampleHash;stderr_sha=$sampleHash}
        samples=$m
    }
}
function New-Trial {
    JsonRoundTrip ([ordered]@{format='wang-windows-soak/1';fixture='windows-server-soak-v1';
        profile=$pin.profile;commit=$pin.commit;tree=$pin.tree;fixture_sha=$pin.fixture_sha;
        roles=@((New-Role $false),(New-Role $true))})
}

$ok=Test-WangSoakReceipt (New-Trial) $pin
Check ($ok.shape_and_thresholds_match -and $ok.profile -ceq 'trial-v1' -and
    $ok.roles.Count -eq 2 -and $ok.roles[0].first_median_rss -eq 100 -and $ok.roles[1].last_median_rss -eq 110) 'trial and exact 110% boundary'
Check ((Get-WangSoakMedian ([long[]]@(4,1,3,2))) -eq 2.5) 'even sorted median'
$windows=[long[]]::new(180)
for ($i=0; $i -lt 60; $i++) { $windows[$i]=200; $windows[60+$i]=100; $windows[120+$i]=110 }
$hour=Get-WangSoakMemoryReport $windows 60 $false
Check ($hour.first -eq 100 -and $hour.last -eq 110) 'warmup excluded from measured hour'
Reject { Get-WangSoakMemoryReport ([long[]]@(90,100,101,102,103,104,105)) 1 $true } 'RSS_CREEP'

$bad=New-Trial; $bad.roles[0].samples[2].rss_bytes=111
Reject { Test-WangSoakReceipt $bad $pin } 'RSS_RATIO'
$bad=New-Trial; $bad.roles[0].samples[2].minute=2
Reject { Test-WangSoakReceipt $bad $pin } 'MINUTE_ORDER'
$bad=New-Trial; $bad.roles[0].samples[2].elapsed_ms=240000
Reject { Test-WangSoakReceipt $bad $pin } 'MINUTE_TIME'
$bad=New-Trial; $bad.roles[0].samples[1].pid=99
Reject { Test-WangSoakReceipt $bad $pin } 'SAMPLE_PROCESS'
$bad=New-Trial; $bad.roles[0].samples[1].echoed=0
Reject { Test-WangSoakReceipt $bad $pin } 'WORKLOAD'
$bad=New-Trial; $bad.roles[1].samples[1].first_seq=4
Reject { Test-WangSoakReceipt $bad $pin } 'SEQUENCE'
$bad=New-Trial; $bad.roles[1].samples[1].echo_sha='F'*64
Reject { Test-WangSoakReceipt $bad $pin } 'PAYLOAD_DIGEST'
$bad=New-Trial; $bad.roles[1].host_sha=@($pin.host_sha,'F'*64)
Reject { Test-WangSoakReceipt $bad $pin } 'ROLE_BINDING'
$bad=New-Trial; $bad.roles[1].engine='native-aot'
Reject { Test-WangSoakReceipt $bad $pin } 'ROLE_BINDING'
$bad=New-Trial; $bad.tree='f'*40
Reject { Test-WangSoakReceipt $bad $pin } 'CANDIDATE'
$bad=New-Trial; $bad.roles[0].quiet_after.threads=7
Reject { Test-WangSoakReceipt $bad $pin } 'QUIET_RESIDUE'
$bad=New-Trial; $bad.roles[0].drain.listener_closed=$false
Reject { Test-WangSoakReceipt $bad $pin } 'DRAIN_LISTENER'
$bad=New-Trial; $bad.roles[0].job.forced=$true
Reject { Test-WangSoakReceipt $bad $pin } 'JOB_FORCED'
$bad=New-Trial; $bad.roles[1].job.stderr_eof=$false
Reject { Test-WangSoakReceipt $bad $pin } 'JOB_RESULT'
$accounting=New-Trial; $accounting.roles[1].job.active_at_exit=1
Check ((Test-WangSoakReceipt $accounting $pin).shape_and_thresholds_match) 'transient one immediately after real root wait, then natural zero'
$accounting.roles[1].job.active_final=1
Reject { Test-WangSoakReceipt $accounting $pin } 'JOB_RESULT'
$accounting.roles[1].job.active_final=0
$accounting.roles[1].job.active_at_exit=2
Reject { Test-WangSoakReceipt $accounting $pin } 'JOB_RESULT'
$bad=New-Trial; $bad.profile='qualification-v1'
$qualifiedPin=JsonRoundTrip $pin; $qualifiedPin.profile='qualification-v1'
Reject { Test-WangSoakReceipt $bad $qualifiedPin } 'DURATION'
$bad.roles[0].traffic_ms=259200000; $bad.roles[0].drain.requested_ms=259200100
$bad.roles[0].drain.drained_ms=259200200; $bad.roles[0].drain.exited_ms=259200400
Reject { Test-WangSoakReceipt $bad $qualifiedPin } 'MINUTE_COUNT'
Reject { ConvertFrom-WangSoakReceipt ([Text.Encoding]::UTF8.GetBytes('{"pid":1,"PID":2}')) } 'JSON_KEYS'
Reject { ConvertFrom-WangSoakReceipt ([byte[]]::new(8388609)) } 'JSON_SIZE'

'Windows soak evidence: synthetic validator checks passed; no process or measured soak.'
