# Sunday schedules: focused Windows x64 verification

Foshan, base `c29337a529c64a78a8be244fc76dcc8b0419cb66`. The unchanged Wave18 compiler (SHA-256 `1C1EE377649DDF5DA9972193C3DB567EDA42E4594EA0FB13B38E46E7C37726E9`) was checked for the exact old embedded cron and datetime sources. No compiler, runtime, package registration or other platform changes. This pass verifies explicit source, archive and PE behavior, not an updated embedded CLI or full certification.

- Old cron SHA-256: `53E2DCDBEFBDB5B9B92FAF7E84211CBF300DD982C12A1CE88FFA5918B1D0BDBC`.
- New cron SHA-256: `08BF3DF3AE6EDBDC4F38CA5F14403E358395B57A29783272421291A4BE4A900B`.
- The module and hand-written tests passed format checks. The bound test file passed `wang-check/1` with zero diagnostics. VM 9/9; native 9/9, zero unsupported. This includes maximal positive int64 steps starting above zero. No generated sweeps.
- All 34 CLI / PE launches entered private Windows Jobs before resume. Each had a deadline of at most 45 seconds. Job active counts reached zero and PID/start-time checks found no survivors. Of these, 12 exits were intentional refusals with the expected diagnostic, not passing schedule computations.

## Reproduce the input boundary

Place a copy of the previous or current `crates/wang-core/stdlib/cron.wang` beside this probe. In copies of `crates/wang-core/stdlib/tests/cron.test.wang` and `examples/stdlib_datetime_cron.wang`, replace only `import cron;` with `import "cron.wang" as cron;` to avoid selecting the frozen built-in. After integration the usual built-in imports can be used directly.

```wang
import "cron.wang" as cron;
import os;

fn main() {
    let expression = os.args().Get(0);
    let schedule = cron.parse_at(expression, 480);
    Io.Println(schedule.next_after(1704557699999));
}
```

Use PowerShell 7 with the same launch limits. Run the baseline with the first three spellings and the candidate with 7 plus the invalid inputs.

```powershell
wang build probe.wang --no-plugins -o out
foreach ($field in '7','SUN','0','8','7-1','5-8','5-7/0','FRI-SUN') {
    wang run probe.wang -- "15 0 * * $field"
    ./out/probe.exe "15 0 * * $field"
}
wang check cron.test.wang --json
wang test cron.test.wang --strict -j 1
wang test cron.test.wang --strict --native -j 1
```

- The baseline rejected 7 in VM and PE (exit 1, `cron: value out of range`); the old SUN VM and 0 PE controls returned 1704557700000. Both candidate paths returned 1704557700000 for 7.
- The candidate rejected 8, 7-1, 5-8, FRI-SUN as out of range and 5-7/0 as a nonpositive step in both VM and PE (exit 1). The offending segment in each message was checked.

## Calendar and consumer

Use the following independent Gregorian reference generator with `$v2` set to the candidate directory and `$ld` to a separate evidence directory. It enumerates local days with .NET rather than applying Wang's schedule math. Each start instant is exclusive. The combined result has 120 ordered groups of five events, spanning the Unix epoch, leap February, a year boundary and five fixed offsets.

```powershell
$lf=[string][char]10
$days=[ordered]@{'7'=@(0); 'SUN,0,7'=@(0); '5-7/2'=@(5,0); '4-7/2'=@(4,6); 'MON-7'=@(1,2,3,4,5,6,0); 'SAT-7'=@(6,0); '*/2'=@(0,2,4,6); '5-7/9223372036854775807'=@(5)}
$rows=[Collections.Generic.List[string]]::new()
$expect=[Collections.Generic.List[string]]::new()
foreach($start in @('1969-12-28T00:15:00Z','2024-02-28T00:15:00Z','2027-12-31T23:59:59Z')){
    foreach($offset in @(-480,0,330,480,840)) {
        $utc=[DateTimeOffset]$start
        $local=$utc.ToOffset([TimeSpan]::FromMinutes($offset))
        $first=[DateTimeOffset]::new($local.Year,$local.Month,$local.Day,0,15,0,$local.Offset)
        if($first -le $utc){$first=$first.AddDays(1)}
        foreach($expr in $days.Keys) {
            $rows.Add(('    batch("15 0 * * {0}", {1}, {2});' -f $expr,$offset,$utc.ToUnixTimeMilliseconds()))
            $got=0
            for($day=0;$day -lt 35 -and $got -lt 5;$day++) {
                $event=$first.AddDays($day)
                if($days[$expr] -contains [int]$event.DayOfWeek) {
                    $expect.Add($event.ToUnixTimeMilliseconds().ToString())
                    $got++
                }
            }
            if($got -ne 5){throw 'incomplete date reference'}
        }
    }
}
if($expect.Count -ne 600 -or $rows.Count -ne 120){throw 'incomplete reference'}
$startSource=@"
import "cron.wang" as cron;

fn batch(expression: string, offset: int32, start: int64) {
    let schedule = cron.parse_at(expression, offset);
    let events = schedule.next_matches(start, 5);
    AssertEq(events.Len(), 5);
    var i: int32 = 0;
    while i < events.Len() {
        let stamp = events.Get(i);
        Assert(schedule.matches_epoch_ms(stamp));
        Io.Println(stamp);
        i += 1;
    }
}

fn main() {
"@
$expected=($expect -join $lf)+$lf
$oracle=$startSource+$lf+($rows -join $lf)+$lf+'}'+$lf
[IO.File]::WriteAllText((Join-Path $v2 'calendar.wang'),$oracle,[Text.UTF8Encoding]::new($false))
[IO.File]::WriteAllText((Join-Path $ld 'reference.txt'),$expected,[Text.UTF8Encoding]::new($false))
```

From the candidate directory, use a fresh empty directory for each archive, copying **only** the .wanglib, not sources or the .pack.json build report. For both programs the packaged cron and entry source were also compared with the bound files, and the Windows executables checked for x64 PE headers.

```powershell
foreach ($name in 'calendar','stdlib_datetime_cron') {
    wang run "$name.wang"
    wang build "$name.wang" --no-plugins -o out
    & "./out/$name.exe"
    wang build-lib "$name.wang" -o "out/$name.wanglib"
    $cold = New-Item -ItemType Directory "cold-$name"
    Copy-Item "out/$name.wanglib" $cold
    Push-Location $cold
    try { wang run "$name.wanglib" } finally { Pop-Location }
}
openspec validate expand-weekday-sunday-alias --strict
openspec validate stdlib-cron --type spec --strict
```

- VM, cold archive and PE each matched all 600 .NET timestamps (7656 UTF-8 stdout bytes including LF; SHA-256 `FCB62416E640552E6F98C6874862CCC99E65EDF5901AE2F9C9EF27AAAB227632`).
- The unchanged original example on the frozen VM and all three bound candidate paths produced identical 86 bytes (SHA-256 `7E322F4B8ED6E4E4689C613605D5B3A6F7C626B6501D4F84046FF1DA3D011A62`), ending in `2026-12-07 09:45` plus LF.
