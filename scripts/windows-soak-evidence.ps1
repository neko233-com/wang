#requires -Version 7.5
# Functions only. No process, filesystem, network, environment or clock access.
function Assert-WangSoak([bool]$Pass, [string]$Reason) {
    if (!$Pass) { throw "WANG_SOAK_$Reason" }
}

function Assert-WangSoakFields($Row, [string[]]$Fields) {
    Assert-WangSoak ($Row -is [Collections.IDictionary]) 'SHAPE'
    Assert-WangSoak ($Row.Count -eq $Fields.Count -and
        !(Compare-Object -CaseSensitive @($Row.Keys) $Fields)) 'SHAPE'
}

function Read-WangSoakInt($Value, [long]$Minimum, [long]$Maximum, [string]$Reason) {
    Assert-WangSoak (($Value -is [int] -or $Value -is [long]) -and
        $Value -ge $Minimum -and $Value -le $Maximum) $Reason
    [long]$Value
}

function Assert-WangSoakBool($Value, [bool]$Want, [string]$Reason) {
    Assert-WangSoak ($Value -is [bool] -and $Value -eq $Want) $Reason
}

function Assert-WangSoakHash($Value, [string]$Pattern, [string]$Reason) {
    Assert-WangSoak ($Value -is [string] -and $Value -cmatch $Pattern) $Reason
}

function Assert-WangSoakJsonNode([Text.Json.JsonElement]$Node) {
    if ($Node.ValueKind -eq [Text.Json.JsonValueKind]::Object) {
        $keys = [Collections.Generic.HashSet[string]]::new([StringComparer]::OrdinalIgnoreCase)
        foreach ($field in $Node.EnumerateObject()) {
            Assert-WangSoak ($keys.Count -lt 32 -and $field.Name.Length -le 48 -and $keys.Add($field.Name)) 'JSON_KEYS'
            Assert-WangSoakJsonNode $field.Value
        }
    } elseif ($Node.ValueKind -eq [Text.Json.JsonValueKind]::Array) {
        Assert-WangSoak ($Node.GetArrayLength() -le 4320) 'JSON_ARRAY'
        foreach ($child in $Node.EnumerateArray()) { Assert-WangSoakJsonNode $child }
    } elseif ($Node.ValueKind -eq [Text.Json.JsonValueKind]::String) {
        Assert-WangSoak ($Node.GetString().Length -le 128) 'JSON_STRING'
    }
}

# The caller reads only an owned bounded receipt. Passing this shape/threshold
# checker does not independently authenticate the observer or the raw artifact.
function ConvertFrom-WangSoakReceipt([byte[]]$Bytes) {
    Assert-WangSoak ($null -ne $Bytes -and $Bytes.Length -gt 0 -and $Bytes.Length -le 8MB) 'JSON_SIZE'
    $settings = [Text.Json.JsonDocumentOptions]::new()
    $settings.MaxDepth = 10
    $text = [Text.UTF8Encoding]::new($false,$true).GetString($Bytes)
    $raw = [Text.Json.JsonDocument]::Parse($text,$settings)
    try { Assert-WangSoakJsonNode $raw.RootElement } finally { $raw.Dispose() }
    $text | ConvertFrom-Json -AsHashtable -Depth 10 -DateKind String
}

function Get-WangSoakMedian([long[]]$Values) {
    [Array]::Sort($Values)
    $m = $Values.Count -shr 1
    if ($Values.Count -band 1) { return [decimal]$Values[$m] }
    ([decimal]$Values[$m-1] + [decimal]$Values[$m]) / 2
}

function Read-WangSoakQuiet($Quiet) {
    Assert-WangSoakFields $Quiet @('connections','handles','threads')
    [void](Read-WangSoakInt $Quiet.connections 0 0 'QUIET_CONNECTIONS')
    @{
        handles = Read-WangSoakInt $Quiet.handles 1 1000000 'QUIET_HANDLES'
        threads = Read-WangSoakInt $Quiet.threads 1 4096 'QUIET_THREADS'
    }
}

function Get-WangSoakMemoryReport([long[]]$Rss,[int]$Window,[bool]$CheckCreep) {
    $minutes=$Rss.Count
    Assert-WangSoak ($Window -ge 1 -and $Window -le 60 -and $minutes -ge 3*$Window -and
        $minutes % $Window -eq 0 -and (!$CheckCreep -or $minutes -ge 7*$Window)) 'RSS_WINDOW'
    $hourly = @(for ($k=$window; $k -lt $minutes; $k+=$window) {
        Get-WangSoakMedian $rss[$k..($k+$window-1)]
    })
    $first=$hourly[0];$last=$hourly[-1]
    Assert-WangSoak (10*$last -le 11*$first) 'RSS_RATIO'
    if ($CheckCreep) {
        $tail = $hourly[($hourly.Count-6)..($hourly.Count-1)]
        $increasing = $true
        for ($k=1; $k -lt $tail.Count; $k++) {
        if ($tail[$k] -le $tail[$k-1]) { $increasing=$false }
        }
        Assert-WangSoak (!$increasing -or 100*$tail[-1] -lt 105*$tail[0]) 'RSS_CREEP'
    }
    [ordered]@{first=$first;last=$last;steady=$hourly}
}

# TrustedPin is supplied independently by the caller, never promoted from
# the measured document. No result contains a release approval.
function Test-WangSoakReceipt($Receipt, $TrustedPin) {
    $hash = '^[A-F0-9]{64}$'; $oid = '^[a-f0-9]{40}$'
    Assert-WangSoakFields $TrustedPin @('profile','commit','tree','fixture_sha','cli_sha','player_sha','host_sha','archive_sha')
    Assert-WangSoak ($TrustedPin.profile -is [string] -and $TrustedPin.profile -cin @('trial-v1','qualification-v1')) 'PROFILE'
    Assert-WangSoakHash $TrustedPin.commit $oid 'COMMIT'
    Assert-WangSoakHash $TrustedPin.tree $oid 'TREE'
    foreach ($key in 'fixture_sha','cli_sha','player_sha','host_sha','archive_sha') {
        Assert-WangSoakHash $TrustedPin[$key] $hash 'PIN'
    }
    Assert-WangSoak ($TrustedPin.cli_sha -cne $TrustedPin.player_sha) 'ROLE_IMAGES'
    Assert-WangSoakFields $Receipt @('format','fixture','profile','commit','tree','fixture_sha','roles')
    foreach ($key in 'format','fixture','profile','commit','tree','fixture_sha') {
        Assert-WangSoak ($Receipt[$key] -is [string]) 'CANDIDATE'
    }
    Assert-WangSoak ($Receipt.format -ceq 'wang-windows-soak/1' -and $Receipt.fixture -ceq 'windows-server-soak-v1' -and
        $Receipt.profile -ceq $TrustedPin.profile -and $Receipt.commit -ceq $TrustedPin.commit -and
        $Receipt.tree -ceq $TrustedPin.tree -and $Receipt.fixture_sha -ceq $TrustedPin.fixture_sha) 'CANDIDATE'
    Assert-WangSoak ($Receipt.roles -is [Collections.IList] -and $Receipt.roles.Count -eq 2) 'ROLE_COUNT'
    $qualify = $TrustedPin.profile -ceq 'qualification-v1'
    $minutes = if ($qualify) { 4320 } else { 3 }
    $window = if ($qualify) { 60 } else { 1 }
    $perMinute = if ($qualify) { 600 } else { 4 }
    $roleRows = [Collections.Generic.List[object]]::new()
    $identities = [Collections.Generic.HashSet[string]]::new([StringComparer]::Ordinal)
    for ($r=0; $r -lt 2; $r++) {
        $row = $Receipt.roles[$r]
        Assert-WangSoakFields $row @('role','engine','image_sha','host_sha','archive_sha','pid','start_filetime','traffic_ms',
            'quiet_before','quiet_after','drain','job','samples')
        foreach ($key in 'role','engine','image_sha') {
            Assert-WangSoak ($row[$key] -is [string]) 'ROLE_BINDING'
        }
        if ($r -eq 0) {
            Assert-WangSoak ($row.role -ceq 'source-vm' -and $row.engine -ceq 'interpreter' -and
                $row.image_sha -ceq $TrustedPin.cli_sha -and $null -eq $row.host_sha -and $null -eq $row.archive_sha) 'ROLE_BINDING'
        } else {
            Assert-WangSoak ($row.role -ceq 'native-player-hosted-abi2' -and $row.engine -ceq 'hosted-interpreter' -and
                $row.image_sha -ceq $TrustedPin.player_sha -and $row.host_sha -is [string] -and $row.archive_sha -is [string] -and
                $row.host_sha -ceq $TrustedPin.host_sha -and
                $row.archive_sha -ceq $TrustedPin.archive_sha) 'ROLE_BINDING'
        }
        $process = Read-WangSoakInt $row.pid 1 4294967295 'PID'
        $started = Read-WangSoakInt $row.start_filetime 1 ([long]::MaxValue) 'START'
        Assert-WangSoak ($identities.Add("$process/$started")) 'REUSED_PROCESS'
        $nominal = $minutes * 60000L
        $traffic = Read-WangSoakInt $row.traffic_ms $nominal ($nominal+5000) 'DURATION'
        $pre = Read-WangSoakQuiet $row.quiet_before
        $post = Read-WangSoakQuiet $row.quiet_after
        Assert-WangSoak ($post.handles -le $pre.handles -and $post.threads -le $pre.threads) 'QUIET_RESIDUE'

        $d = $row.drain
        Assert-WangSoakFields $d @('requested_ms','drained_ms','exited_ms','accepted_before',
            'remaining','worker_failures','last_echo_ok','listener_closed')
        $asked = Read-WangSoakInt $d.requested_ms $traffic ($traffic+5000) 'DRAIN_REQUEST'
        $drained = Read-WangSoakInt $d.drained_ms $asked ($asked+5000) 'DRAIN_BOUND'
        [void](Read-WangSoakInt $d.exited_ms $drained ($drained+30000) 'EXIT_BOUND')
        [void](Read-WangSoakInt $d.accepted_before 1 4 'DRAIN_IN_FLIGHT')
        [void](Read-WangSoakInt $d.remaining 0 0 'DRAIN_REMAINING')
        [void](Read-WangSoakInt $d.worker_failures 0 0 'WORKER_FAILURES')
        Assert-WangSoakBool $d.last_echo_ok $true 'DRAIN_ACK'
        Assert-WangSoakBool $d.listener_closed $true 'DRAIN_LISTENER'

        $job=$row.job
        Assert-WangSoakFields $job @('mode','pid','start_filetime','rc','stdout_eof','stderr_eof','natural','forced',
            'active_at_exit','active_final','stdout_sha','stderr_sha')
        Assert-WangSoak ($job.mode -is [string] -and $job.mode -ceq 'BeforeExecution' -and
            (Read-WangSoakInt $job.pid $process $process 'JOB_ID') -eq $process -and
            (Read-WangSoakInt $job.start_filetime $started $started 'JOB_ID') -eq $started) 'JOB_MODE'
        # Initial accounting is a raw snapshot after the real root wait, not
        # the post-EOF ownership result. Only the latter may certify drain.
        [void](Read-WangSoakInt $job.active_at_exit 0 1 'JOB_RESULT')
        foreach ($name in 'rc','active_final') {
            [void](Read-WangSoakInt $job[$name] 0 0 'JOB_RESULT')
        }
        foreach ($name in 'stdout_eof','stderr_eof','natural') { Assert-WangSoakBool $job[$name] $true 'JOB_RESULT' }
        Assert-WangSoakBool $job.forced $false 'JOB_FORCED'
        Assert-WangSoakHash $job.stdout_sha $hash 'JOB_LOG'
        Assert-WangSoakHash $job.stderr_sha $hash 'JOB_LOG'

        Assert-WangSoak ($row.samples -is [Collections.IList] -and $row.samples.Count -eq $minutes) 'MINUTE_COUNT'
        $rss = [long[]]::new($minutes)
        $previous = 0L
        for ($i=0; $i -lt $minutes; $i++) {
            $m = $row.samples[$i]
            Assert-WangSoakFields $m @('minute','elapsed_ms','pid','start_filetime','rss_bytes','handles','threads',
                'sent','echoed','faults','first_seq','last_seq','sent_sha','echo_sha','p50_us','p95_us','p99_us')
            $n = $i+1
            [void](Read-WangSoakInt $m.minute $n $n 'MINUTE_ORDER')
            [void](Read-WangSoakInt $m.pid $process $process 'SAMPLE_PROCESS')
            [void](Read-WangSoakInt $m.start_filetime $started $started 'SAMPLE_PROCESS')
            $t = Read-WangSoakInt $m.elapsed_ms ($n*60000L) ([Math]::Min($n*60000L+5000,$traffic)) 'MINUTE_TIME'
            Assert-WangSoak ($t-$previous -ge 55000 -and $t-$previous -le 65000) 'MINUTE_GAP'
            $previous=$t
            $rss[$i] = Read-WangSoakInt $m.rss_bytes 1 17592186044416L 'RSS_SAMPLE'
            [void](Read-WangSoakInt $m.handles 1 1000000 'HANDLE_SAMPLE')
            [void](Read-WangSoakInt $m.threads 1 4096 'THREAD_SAMPLE')
            [void](Read-WangSoakInt $m.sent $perMinute $perMinute 'WORKLOAD')
            [void](Read-WangSoakInt $m.echoed $perMinute $perMinute 'WORKLOAD')
            [void](Read-WangSoakInt $m.faults 0 0 'WORKLOAD')
            [void](Read-WangSoakInt $m.first_seq ($i*$perMinute+1) ($i*$perMinute+1) 'SEQUENCE')
            [void](Read-WangSoakInt $m.last_seq ($n*$perMinute) ($n*$perMinute) 'SEQUENCE')
            Assert-WangSoakHash $m.sent_sha $hash 'PAYLOAD_DIGEST'
            Assert-WangSoakHash $m.echo_sha $hash 'PAYLOAD_DIGEST'
            Assert-WangSoak ($m.echo_sha -ceq $m.sent_sha) 'PAYLOAD_DIGEST'
            $p50 = Read-WangSoakInt $m.p50_us 0 2000000 'LATENCY'
            $p95 = Read-WangSoakInt $m.p95_us $p50 2000000 'LATENCY'
            [void](Read-WangSoakInt $m.p99_us $p95 2000000 'LATENCY')
        }
        $memory = Get-WangSoakMemoryReport $rss $window $qualify
        $roleRows.Add([ordered]@{role=$row.role;minutes=$minutes;first_median_rss=$memory.first;
            last_median_rss=$memory.last;steady_medians=$memory.steady})
    }
    [ordered]@{format='wang-windows-soak-validation/1';profile=$TrustedPin.profile;
        candidate=$TrustedPin.commit;shape_and_thresholds_match=$true;roles=$roleRows.ToArray()}
}
