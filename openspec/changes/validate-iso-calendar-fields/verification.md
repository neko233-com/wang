# ISO input: focused Windows x64 verification

Foshan, base `ea3d74268f8daeff30f0710d95f19b5cdc86ff9e`. The frozen CLI SHA-256 was `7E1390D2EA3C0A40D8C6CA2C03E23C7954D29C18B6444EEC55754464F543C0F2`; the embedded prior datetime source matched `FDF040ED67C9EC8EA3CAB01382140A6C0A953895E2CFBC23E9B674CC5C36F245`. Candidate `datetime.wang` SHA-256: `07FB40205CB92C19839BACB91E9CA869E4145CAFE62264E90D3578B5A9E065B9`. This checks Wang sources using the same compiler, not a rebuilt embedded CLI or full ISO compliance.

## Reproduce the control and local tests

Use isolated old and new directories, with the corresponding `crates/wang-core/stdlib/datetime.wang` copied into each. For the candidate, copy the hand-written `crates/wang-core/stdlib/tests/datetime.test.wang` and `examples/stdlib_datetime_cron.wang`, changing only `import datetime;` to `import "datetime.wang" as datetime;`. Leave cron unchanged. After integration the regular built-in imports can be used with a rebuilt CLI.

Use this probe with the old package in VM and a native build:

```wang
import "datetime.wang" as datetime;

fn show(raw: string) {
    Io.Println(datetime.parse_iso(raw).format("yyyy-MM-dd HH:mm:ss.SSS ZZ"));
}

fn main() {
    show("2023-02-29");
    show("2024-02-29T25:15:00Z");
    show("2024-02-29T12:34:56.125notes");
    show("2024-02-29T12:34:56+08:60");
    show("2024-02-29T12:34:56.7899+08:00");
}
```

The old VM and PE agreed: March 1 instead of a rejected non-leap day; 01:15 on the same day instead of rejecting hour 25; 125 ms despite trailing text; and +09:00 instead of rejecting offset minute 60. The valid control preserved 789 ms and +08:00.

```pwsh
wang format datetime.wang --check
wang format datetime.test.wang --check
wang check datetime.test.wang --json
wang test datetime.test.wang --strict -j 1
wang test datetime.test.wang --strict --native -j 1
```

Both format checks passed; `wang-check/1` was ok with zero diagnostics. VM 10/10 and PE 10/10, no unsupported or skipped cases. Year 0000 and hour-only offsets are included. No generated duration or zone sweep was run.

## Rejections

Save as `reject.wang` next to the candidate. The normal Wang tests cannot simply continue after an uncaught Panic, so run each failure as an independent process.

```wang
import "datetime.wang" as datetime;
import os;

fn main() {
    Io.Println(datetime.parse_iso(os.args().Get(0)).to_epoch_ms());
}
```

```pwsh
$bad=[ordered]@{
    'date'=@('2023-02-29','1900-02-29','2024-04-31','2024-00-10','2024-01-00','2024/02/29','2024-02-29Z')
    'date separator'=@('2024-02-29_12:34:56')
    'time'=@('2024-02-29T24:00:00','2024-02-29T25:15:00Z','2024-02-29T23:60:00','2024-02-29T23:59:60','2024-02-29T23.59:59')
    'fraction'=@('2024-02-29T12:34:56.Z','2024-02-29T12:34:56.５')
    'suffix'=@('2024-02-29T12:34:56.125notes','2024-02-29T12:34:56Zextra')
    'offset'=@('2024-02-29T12:34:56+08:60','2024-02-29T12:34:56-24','2024-02-29T12:34:56+08:','2024-02-29T12:34:56+8','2024-02-29T12:34:56+05a30')
}
wang build reject.wang --no-plugins -o out
foreach ($category in $bad.Keys) {
    foreach ($raw in $bad[$category]) {
        $vm = wang run reject.wang -- $raw 2>&1
        if ($LASTEXITCODE -ne 1 -or !($vm -join " ").Contains("invalid ISO $category")) { throw $raw }
        $pe = ./out/reject.exe $raw 2>&1
        if ($LASTEXITCODE -ne 1 -or !($pe -join " ").Contains("invalid ISO $category")) { throw $raw }
    }
}
```

Each of the 22 cases was rejected with exit 1 and the stated category in both VM and PE. The first input per category also failed with the same reason in an isolated archive (six additional refusals).

## Gregorian reference and example

PowerShell 7 reference generator, `$v2` set to the candidate directory. For each month in eight years it uses .NET's Gregorian month length and Unix time for UTC midnight. It subtracts the stated numeric minutes explicitly, so it does not depend on host time zones or on .NET accepting a ±23:59 zone. Compare the three outputs from `oracle.wang` to the entire `$expected` string.

```pwsh
$lf=[string][char]10
$ic=[Globalization.CultureInfo]::InvariantCulture
$rows=[Collections.Generic.List[string]]::new()
$expect=[Collections.Generic.List[string]]::new()
$rows.Add('import "datetime.wang" as datetime;')
$rows.Add('fn emit(raw: string) {')
$rows.Add('    let t = datetime.parse_iso(raw);')
$rows.Add('    Io.Println(ToString(t.to_epoch_ms()) + ":" + ToString(t.offset()));')
$rows.Add('}')
$zones=[ordered]@{''=0;'Z'=0;'+08'=480;'-04'=-240;'+0545'=345;'-03:30'=-210;'+23:59'=1439;'-2359'=-1439}
$z=@($zones.Keys)
$index=0
$years=@(1,1600,1900,1969,1970,2000,2100,9999)
foreach($year in $years){
    $rows.Add("fn year$year() {")
    foreach($month in 1..12){
        $day=[DateTime]::DaysInMonth($year,$month)
        $local=[DateTimeOffset]::new($year,$month,$day,0,0,0,[TimeSpan]::Zero)
        $date=$local.ToString('yyyy-MM-dd',$ic)
        $rows.Add(('    emit("{0}");' -f $date))
        $expect.Add(('{0}:0' -f $local.ToUnixTimeMilliseconds()))
        foreach ($case in @(0,1)){
            $zone=$z[$index % $z.Count]
            $offset=$zones[$zone]
            if ($case -eq 0){
                $clock='T00:00:00.7'
                $ms=700
            } else {
                $clock=' 23:59:59.987654321'
                $ms=86399987
            }
            $rows.Add(('    emit("{0}{1}{2}");' -f $date,$clock,$zone))
            $expect.Add(('{0}:{1}' -f ($local.ToUnixTimeMilliseconds()+$ms-60000L*$offset),$offset))
            $index++
        }
    }
    $rows.Add('}')
}
$rows.Add('fn main() {')
foreach($year in $years){$rows.Add("    year$year();")}
$rows.Add('}')
[IO.File]::WriteAllText((Join-Path $v2 'oracle.wang'),($rows -join $lf)+$lf,[Text.UTF8Encoding]::new($false))
$expected=($expect -join $lf)+$lf
```

- For each entry use `wang run <entry>.wang`, `wang build <entry>.wang --no-plugins -o out` then run the x64 executable, and `wang build-lib <entry>.wang -o <entry>.wanglib` then `wang run <entry>.wanglib` with only the archive in a fresh directory. For reject, pass `-- <timestamp>` to the runner. Each cold archive contained the exact entry and candidate datetime source; binaries were checked for MZ, PE and AMD64 headers.
- VM, cold archive and PE exactly matched all 288 epoch/offset pairs, 5097 UTF-8 bytes including LF, SHA-256 `0D9831B71936D76D8C92A3C15EF21BFE5AFBA1C01C1C09910E62BCEF5BA7DF9F`.
- `examples/stdlib_datetime_cron.wang` produced identical stdout with the original import and all three explicitly bound candidate paths. Five lines, 86 bytes, SHA-256 `7E322F4B8ED6E4E4689C613605D5B3A6F7C626B6501D4F84046FF1DA3D011A62`. The final trigger remains `2026-12-07 09:45`.
- All CLI/PE launches entered a private Windows Job before execution with deadlines of at most 30 seconds. One preliminary format check requested indentation changes and exited under the same cleanup guard; the corrected checks passed. All 73 retained process receipts reported zero active children; 50 were expected refusals. PID/start-time checks found no survivors. Only the change and stdlib-datetime were validated with OpenSpec strict. No Cargo, whole-suite, remote CI or other platform run.
