#requires -Version 7.4
# Generate deterministic package-level test oracles, not runtime self-comparisons.
param([switch]$Check)
$ErrorActionPreference='Stop'
[Threading.Thread]::CurrentThread.CurrentCulture=[Globalization.CultureInfo]::InvariantCulture
$root=[IO.Path]::GetFullPath("$PSScriptRoot/../crates/wang-core/stdlib/tests")
$groups=[ordered]@{}
$seen=[Collections.Generic.HashSet[string]]::new([StringComparer]::Ordinal)
function Case($Group,$Body) {
    if (!$seen.Add($Body)) { throw "Duplicate in $Group : $Body" }
    if (!$groups.Contains($Group)) { $groups[$Group]=[Collections.Generic.List[string]]::new() }
    $name=$Group.Replace('/','_') + ('_{0:D2}_{1:D2}' -f $i,$j)
    $groups[$Group].Add("@Test fn $name() { $Body }")
}
function BoolText([bool]$v) { if ($v) {'true'} else {'false'} }
function Hex([byte[]]$bytes) { [Convert]::ToHexString($bytes).ToLowerInvariant() }
if (![BitConverter]::IsLittleEndian) { throw 'Oracles require little-endian BitConverter' }
$edge=@(-9223372036854775807L,-4294967297L,-2147483648L,-65536,-256,-128,-1,0,1,127,255,256,65535,2147483647,4294967296L,9223372036854775807L)
$offsets=@(-720,-660,-480,-330,-60,-1,0,1,60,210,330,345,480,570,765,840)
$epochs=@(-2203891200001L,-86400001,-86400000,-3600001,-60001,-1000,-1,0,999,60000,86399999,951782400000L,1709164800000L,2147483648000L,4107542400000L,13574563200000L)
$units=@(1,10,100,1000,60000,3600000,86400000,604800000)
for ($i=0; $i -lt 16; $i++) {
    for ($j=0; $j -lt 16; $j++) {
        $a=$edge[$i]; $b=$edge[$j]
        $lo=Hex ([BitConverter]::GetBytes([int64]$a))
        $hi=Hex ([BitConverter]::GetBytes([int64]$b))
        Case server/pair "let p = server.pack_i64($a, $b); AssertEq(p, Crypto.HexDecodeBytes(""$lo$hi"")); AssertEq(server.unpack_i64(p.Slice(8, 16)), $b);"
        $size=16*$i+$j+1
        $hdr=Hex ([BitConverter]::GetBytes([uint32]$size))
        Case server/framing "let p = Bytes.New($size); p[$($size-1)] = $($size%256); let f = server.frame(p); AssertEq(f.Slice(0, 4), Crypto.HexDecodeBytes(""$hdr"")); AssertEq(f.Len(), $($size+4)); AssertEq(f[$($size+3)], $($size%256));"
        $n=([long]$i -shl 28) + ($j -shl 12) + 257
        $hex=Hex ([BitConverter]::GetBytes([uint32]$n))
        Case server/length "AssertEq(server.frame_len(Crypto.HexDecodeBytes(""$hex"")), $n);"

        $word='字' * $i
        $gap=[Math]::Max(0,$j-$i)
        $left=' ' * ($gap -shr 1)
        $right=' ' * ($gap-($gap -shr 1))
        Case cli/center "let s = cli.bold(""$word""); AssertEq(cli.strip_ansi(cli.center(s, $j)), ""$left$word$right"");"
        $gapText=' ' * $gap
        Case cli/padding "AssertEq(cli.pad_left(""$word"", $j), ""$gapText$word""); AssertEq(cli.pad_right(""$word"", $j), ""$word$gapText"");"
        $pct=if (!$i) {0} else {[int][math]::Floor(100*[math]::Min($i,$j)/$i)}
        Case cli/progress "let p = cli.progress($i, 7, ""work""); p.advance($j); AssertEq(p.percent(), $pct); Assert(p.render().EndsWith("" $pct%""));"

        $epoch=$epochs[$i]; $off=$offsets[$j]
        $dt=[DateTimeOffset]::FromUnixTimeMilliseconds($epoch).ToOffset([TimeSpan]::FromMinutes($off))
        $stamp=$dt.ToString('yyyy-MM-dd HH:mm:ss')
        Case datetime/zone "let d = datetime.from_epoch_ms_at($epoch, $off); AssertEq(d.format(""yyyy-MM-dd HH:mm:ss""), ""$stamp""); AssertEq(d.to_utc().to_epoch_ms(), $epoch);"
        $ms=$units[$i%8]*$(if ($i -lt 8){-1}else{1})
        $delta=$j-8
        $total=$ms+$delta
        Case datetime/duration "let a = datetime.duration_of_millis($ms); let b = datetime.duration_of_millis($delta); let t = a.plus(b); AssertEq(t.to_seconds(), $([math]::Truncate($total/1000))); AssertEq(t.to_minutes(), $([math]::Truncate($total/60000))); AssertEq(t.to_millis(), $total); AssertEq(a.to_millis(), $ms);"
        $weekday=[int]$dt.DayOfWeek
        Case cron/zone "let c = cron.parse_at(""0-29 * * * MON-FRI"", $off); AssertEq(c.matches_epoch_ms($epoch), $(BoolText ($dt.Minute -lt 30 -and $weekday -in 1..5)));"
        $day=$j+1; $dom=$i+1
        $match=$day -eq $dom -or [int]([DateTime]::new(2024,1,$day)).DayOfWeek -eq 0
        Case cron/day_or_week "let c = cron.parse(""0 9 $dom * SUN""); AssertEq(c.matches_date(2024, 1, $day, 9, 0), $(BoolText $match)); Assert(!c.matches_date(2024, 1, $day, 9, 1));"
        $step=$i+1; $minute=4*$j-1
        $next=([math]::Floor($minute/$step)+1)*$step
        if ($next -gt 59) { $next=60 }
        if ($minute -lt 0) { $next=0 }
        Case cron/next_minute "let c = cron.parse(""*/$step * * * *""); AssertEq(c.next_after($($minute*60000+59999)), $($next*60000));"

        $x=$i-8; $y=$j-8
        Case sync/compare_exchange "let a = sync.atomic_i64($x); AssertEq(a.cas($y, 77, ""seq_cst""), $(BoolText ($x -eq $y))); AssertEq(a.load(""seq_cst""), $(if ($x -eq $y){77}else{$x}));"
        Case sync/fetch "let a = sync.atomic_i64($x); AssertEq(a.add($y, ""seq_cst""), $x); AssertEq(a.sub($x, ""seq_cst""), $($x+$y)); AssertEq(a.load(""seq_cst""), $y);"
        # Exhaustive operation sequences, without assertions on wall-clock latency.
        $body='let s = stopwatch.create();'
        $seq=16*$i+$j
        foreach ($shift in 6,4,2,0) {
            $op=@('start','stop','reset','restart')[($seq -shr $shift) -band 3]
            $body += " s.$op(); AssertEq(s.is_running(), $(BoolText ($op -in 'start','restart')));"
            if ($op -eq 'reset') { $body += ' AssertEq(s.elapsed_ms(), 0);' }
        }
        Case stopwatch/transitions $body
        # Vary both the number of surviving components and the depth to unwind.
        $base=('seg/' * $i)+'base'
        $tail=@('file.txt','space here','dot.name','.hidden')[$j%4]
        $middle=('./tmp//' * $j)+('../' * $j)
        Case fs/segments "let p = fs.normalize(""$base/${middle}$tail""); AssertEq(p, fs.join(""$base"", ""$tail"")); Assert(fs.is_absolute(p)); AssertEq(fs.normalize(p), p);"

        if ($i -lt 8 -and $j -lt 8) {
            # The interpreter clamps read capacity to [1, 1 MiB], even for zero.
            $expect='0123456'.Substring($i,[Math]::Min([Math]::Max($j,1),7-$i))
            Case io/seek_read "let dir = fs.temp_dir(""read-$i-$j""); let path = fs.join(dir, ""x.txt""); io.write_all(path, ""0123456""); let f = io.open(path, ""r""); AssertEq(io.seek(f, $i, 0), $i); let text = io.read(f, $j); io.close(f); fs.grant(""delete""); fs.remove(path); fs.remove(dir); fs.revoke(""delete""); AssertEq(text, ""$expect"");"
        }
    }
}
foreach ($group in $groups.Keys) {
    $package = $group.Split('/')[0]
    $leaf = $group.Split('/')[1]
    $stem = ($leaf.Split('_') | ForEach-Object { $_.Substring(0,1).ToUpperInvariant() + $_.Substring(1) }) -join ''
    $file = "$root/$package/$stem.test.wang"
    $lines = @(
        '// Generated by scripts/generate-builtin-tests.ps1. Edit the generator.'
        "import $package;"
        if ($package -eq 'io') { 'import fs;' }
        $groups[$group]
    )
    $text = ($lines -join [char]10) + [char]10
    if ($Check) {
        if (![string]::Equals([IO.File]::ReadAllText($file),$text,[StringComparison]::Ordinal)) {
            throw "Stale vector or incorrect line endings: $file"
        }
    } else {
        [void][IO.Directory]::CreateDirectory([IO.Path]::GetDirectoryName($file))
        [IO.File]::WriteAllText($file,$text)
    }
}
"$($groups.Count) groups, $($seen.Count) distinct builtin cases"
