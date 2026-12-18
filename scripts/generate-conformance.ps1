#requires -Version 7.2
# Independent, deterministic expected values. The checked-in corpus needs no generator at runtime.
param([switch]$Check)
$ErrorActionPreference = 'Stop'
[Threading.Thread]::CurrentThread.CurrentCulture = [Globalization.CultureInfo]::InvariantCulture
$root = Join-Path $PSScriptRoot '../tests/conformance'
$groups = [ordered]@{}
function Case([string]$group, [string]$body) {
    if (!$groups.Contains($group)) { $groups[$group] = [Collections.Generic.List[string]]::new() }
    $groups[$group].Add($body)
}
function BoolText([bool]$v) { if ($v) { 'true' } else { 'false' } }
function Hex([byte[]]$v) { [Convert]::ToHexString($v).ToLowerInvariant() }

for ($i = 0; $i -lt 256; $i++) {
    # Permuted inputs include negative numbers, zero, powers of two and sign boundaries.
    $a = $i - 128
    $b = (73 * $i + 19) % 257 - 128
    $d = if ($b -eq 0) { 1 } else { $b }
    $n = $i % 17
    $x = "let a: int = $a; let b: int = $b;"
    Case int/precedence "$x AssertEq(a + b * 7 - 3, $($a + $b * 7 - 3));"
    Case int/parentheses "$x AssertEq((a + 7) * (b - 3), $(($a+7)*($b-3)));"
    Case int/quotient "let x: int = $($a*101); AssertEq(x / ($d), $([math]::Truncate($a*101/$d)));"
    Case int/remainder "let x: int = $($a*313); AssertEq(x % ($d), $(($a*313)%$d));"
    Case int/wide "let x: int64 = $(4294967296L+$a); AssertEq(x * 13, $((4294967296L+$a)*13));"
    Case int/compound "var x: int = $a; x += $b; x *= 3; x -= $i; AssertEq(x, $(($a+$b)*3-$i));"
    Case int/ordering "$x AssertEq(a < b, $(BoolText ($a -lt $b))); AssertEq(a >= b, $(BoolText ($a -ge $b)));"
    Case int/logic "$x AssertEq((a < 0 || b > 0) && !(a == b), $(BoolText (($a -lt 0 -or $b -gt 0) -and $a -ne $b)));"
    Case math/extrema "$x AssertEq(Math.Imin(a, b), $([Math]::Min($a,$b))); AssertEq(Math.Imax(a, b), $([Math]::Max($a,$b)));"
    Case math/abs "let x: int = $a; AssertEq(Math.Iabs(x), $([Math]::Abs($a)));"
    Case math/sqrt "AssertEq(Math.Sqrt($($i*$i)), $i.0);"
    Case math/floor "AssertEq(Math.Floor($a.0 / 8.0), $([Math]::Floor($a/8)).0);"
    Case math/ceil "AssertEq(Math.Ceil($a.0 / 8.0), $([Math]::Ceiling($a/8)).0);"
    Case math/fraction "let x: float64 = $a.0 / 8.0; AssertEq(x * 16.0, $($a*2).0);"
    Case flow/branch "$x var k = a; if (b > a) { k = b; } else { k -= 1; } AssertEq(k, $(if($b -gt $a){$b}else{$a-1}));"
    Case flow/range "var s: int = $a; for j in 0..$n { s += j; } AssertEq(s, $($a+$n*($n-1)/2));"
    Case flow/while "var v: int = $i; var k = 0; while (v > 0) { v -= 7; k += 1; } AssertEq(k, $([Math]::Ceiling($i/7)));"
    Case flow/break "var s: int = $a; for j in 0..20 { if (j == $n) { break; } s += 3; } AssertEq(s, $($a+3*$n));"
    Case flow/continue "var s: int = $a; for j in 0..$n { if (j % 2 == 0) { continue; } s += j; } AssertEq(s, $($a+[Math]::Floor($n/2)*[Math]::Floor($n/2)));"
    Case flow/short_circuit "let x: int = $i; let zero = x - $i; Assert(x == $i || 1 / zero == 0); Assert(!(x != $i && 1 / zero == 0));"

    $word = "Ab$($i)Xy"
    $prefix = 'x' * $n
    $s = "$prefix$word"
    $pat = if ($i % 3 -eq 0) { 'zz' } else { 'Ab' }
    Case text/index "let s = ""$s""; AssertEq(s.IndexOf(""$pat""), $($s.IndexOf($pat,[StringComparison]::Ordinal)));"
    Case text/ends "let s = ""$s""; Assert(s.EndsWith(""$word"")); AssertEq(s.StartsWith(""Ab""), $(BoolText ($n -eq 0)));"
    Case text/replace "let s = ""$word--$word--""; AssertEq(s.Replace(""--"", ""$prefix""), ""$word$prefix$word$prefix"");"
    Case text/case "let s = ""$s""; AssertEq(s.ToLower(), ""$($s.ToLowerInvariant())""); AssertEq(s.ToUpper(), ""$($s.ToUpperInvariant())"");"
    Case text/trim "AssertEq(""  $s\t "".Trim(), ""$s"");"
    Case text/interpolation "let x: int = $a; AssertEq(""v={x}!"", ""v=$a!"");"
    Case text/concat "var s = ""$word""; let old = s; s += ""-$a""; AssertEq(old, ""$word""); AssertEq(s, ""$word-$a"");"
    Case text/parse "AssertEq(""$($a*12031)"".ToI64(), $($a*12031));"

    $payload = "$word" + ('p' * $i)
    $raw = [Text.Encoding]::UTF8.GetBytes($payload)
    $b64 = [Convert]::ToBase64String($raw)
    $sha1 = Hex ([Security.Cryptography.SHA1]::HashData($raw))
    Case codec/sha1 "AssertEq(Crypto.Sha1(""$payload""), ""$sha1"");"
    $sha = [Security.Cryptography.SHA256]::Create()
    try { $digest = Hex $sha.ComputeHash($raw) } finally { $sha.Dispose() }
    Case codec/sha256 "AssertEq(Crypto.Sha256(""$payload""), ""$digest"");"
    Case codec/base64 "AssertEq(Crypto.Base64Encode(""$payload""), ""$b64""); AssertEq(Crypto.Base64Decode(""$b64""), ""$payload"");"
    $hex = Hex ([Text.Encoding]::UTF8.GetBytes($s))
    Case codec/hex "AssertEq(Crypto.HexEncode(""$s""), ""$hex""); AssertEq(Crypto.HexDecode(""$hex""), ""$s"");"
    Case codec/json "let v = Json.Parse(r#""{""id"":$a,""label"":""$word""}""#); AssertEq(Json.AsI64(Json.Get(v, ""id"")), $a); AssertEq(Json.AsString(Json.Get(v, ""label"")), ""$word"");"

    Case collections/list "let xs: List<int> = List.New(); xs.Push($a); xs.Push($b); AssertEq(xs.Pop(), $b); AssertEq(xs.Get(0), $a); AssertEq(xs.Len(), 1);"
    Case collections/join "let xs: List<string> = List.New(); xs.Push(""$word""); xs.Push(""$a""); AssertEq(xs.Join(""|""), ""$word|$a"");"
    Case collections/map "let m: Map<string, int> = Map.New(); m.Set(""$s"", $a); m.Set(""$s"", $b); AssertEq(m.Get(""$s""), $b); AssertEq(m.Len(), 1);"
    Case collections/set "let xs: Set<string> = Set.New(); xs.Add(""$word""); xs.Add(""$word""); Assert(xs.Has(""$word"")); AssertEq(xs.Len(), 1);"
    Case collections/queue "let q: Queue<int> = Queue.New(); q.Enqueue($a); q.Enqueue($b); AssertEq(q.Dequeue(), $a); AssertEq(q.Peek(), $b);"
    Case collections/alias "let xs: List<int> = List.New(); let ys = xs; ys.Push($a); AssertEq(xs.Get(0), $a);"

    $year = 1850 + $i
    $month = 1 + $i % 12
    Case calendar/leap "AssertEq(datetime.is_leap_year($year), $(BoolText ([DateTime]::IsLeapYear($year)))); AssertEq(datetime.days_in_month($year, 2), $([DateTime]::DaysInMonth($year,2)));"
    Case calendar/month "AssertEq(datetime.days_in_month($year, $month), $([DateTime]::DaysInMonth($year,$month)));"
    $date = [DateTimeOffset]::new($year,$month,1,$i%24,$i%60,0,[TimeSpan]::Zero)
    Case calendar/epoch "let dt = datetime.of($year, $month, 1, $($i%24), $($i%60), 0); AssertEq(dt.to_epoch_ms(), $($date.ToUnixTimeMilliseconds()));"
    Case calendar/rollover "let dt = datetime.from_epoch_ms($($date.ToUnixTimeMilliseconds())).minus_days(1); AssertEq(dt.day(), $($date.AddDays(-1).Day)); AssertEq(dt.month(), $($date.AddDays(-1).Month));"
}
# A 32 x 32 Cartesian grid exercises interactions, not repeated runs.
# Each axis is exposed in the test name so a failing pair is reproducible.
for ($i = 0; $i -lt 1024; $i++) {
    $u = $i -shr 5
    $v = $i % 32
    $a = $u - 16
    $b = $v - 16
    $d = if ($b -lt 0) { $b } else { $b + 1 }
    $x = "let x: int = $a; let y: int = $b;"
    $q = [int][math]::Truncate($a * 37 / $d)
    $r = $a * 37 - $q * $d
    Case grid/divmod "let x: int = $a; let y: int = $d; AssertEq(x * 37 / y, $q); AssertEq(x * 37 % y, $r);"
    Case grid/ordering "$x AssertEq((x < y) || (x == y), $(BoolText ($a -le $b))); AssertEq(x != y, $(BoolText ($a -ne $b)));"
    Case grid/short_and "$x AssertEq(y != 0 && x % y == 0, $(BoolText ($b -ne 0 -and $a%$b -eq 0)));"
    Case grid/short_or "$x AssertEq(y == 0 || x / y > 0, $(BoolText ($b -eq 0 -or [Math]::Truncate($a/$b) -gt 0)));"
    Case grid/quadratic "$x AssertEq((x + y) * (x - y), $($a*$a-$b*$b));"
    Case grid/fraction "$x let t = (x as float64) + (y as float64) / 32.0; AssertEq(Math.Floor(t), $([Math]::Floor($a+$b/32)).0); AssertEq(Math.Ceil(t), $([Math]::Ceiling($a+$b/32)).0);"
    $wide = 4294967296L * $a + $b
    Case grid/wide_division "let n: int64 = $wide; AssertEq(n / 1024, $([math]::Truncate($wide/1024))); AssertEq(n % 1024, $($wide%1024));"
    Case grid/swap "$x var left = x; var right = y; if (left > right) { let tmp = left; left = right; right = tmp; } AssertEq(left, $([math]::Min($a,$b))); AssertEq(right, $([math]::Max($a,$b)));"

    $k = [Math]::Min($u,$v)
    Case loops/stop "var s = 0; for j in 0..$u { if (j >= $v) { break; } s += j * j; } AssertEq(s, $($k*($k-1)*(2*$k-1)/6));"
    Case loops/skip "var s = 0; for j in 0..$u { if (j == $v) { continue; } s += j + 1; } AssertEq(s, $($u*($u+1)/2-$(if ($v -lt $u){$v+1}else{0})));"
    Case loops/nested "var s = 0; for j in 0..$u { for k in 0..$v { s += j - k; } } AssertEq(s, $($u*$v*($u-$v)/2));"
    Case loops/euclid "var x = $u; var y = $v; while (y != 0) { let t = x % y; x = y; y = t; } AssertEq(x, $([bigint]::GreatestCommonDivisor($u,$v)));"

    $s = "k$u"
    $t = "k$v"
    $len = if ($u -eq $v) {1} else {2}
    Case structures/key_collision "let m: Map<string, int> = Map.New(); m.Set(""$s"", 1); m.Set(""$t"", 2); AssertEq(m.Len(), $len); AssertEq(m.Get(""$s""), $(3-$len));"
    Case structures/set_membership "let z: Set<string> = Set.New(); z.Add(""$s""); AssertEq(z.Has(""$t""), $(BoolText ($u -eq $v))); z.Add(""$t""); AssertEq(z.Len(), $len);"
    Case structures/list_update "let z: List<int> = List.New(); z.Push($a); z.Push($b); let other = z; other.Set(0, z.Get(1)); AssertEq(z.Get(0), $b); AssertEq(z.Len(), 2);"
    Case structures/lifo "let z: List<int> = List.New(); z.Push($a); z.Push($b); AssertEq(z.Pop(), $b); AssertEq(z.Pop(), $a); AssertEq(z.Len(), 0);"
    Case structures/fifo "let q: Queue<int> = Queue.New(); q.Enqueue($a); q.Enqueue($b); AssertEq(q.Dequeue(), $a); q.Enqueue($a); AssertEq(q.Dequeue(), $b); AssertEq(q.Dequeue(), $a);"

    $buf = '0123456789abcdefghijklmnopqrstuv'
    $byte = ($u*37+$v) % 256
    $end = [math]::Max($u,$v)+1
    $start = $k
    $fragment = $buf.Substring($start,$end-$start)
    $p = "let z: bytes = b""$buf"";"
    Case buffers/alias "$p let w = z; w[$u] = $byte; AssertEq(z[$u], $byte); AssertEq(z[$v], $(if($u -eq $v){$byte}else{[int]$buf[$v]}));"
    Case buffers/view "$p let w = z.View(); w.Set($v, $byte); AssertEq(z[$v], $byte); AssertEq(w[$u], $(if($u -eq $v){$byte}else{[int]$buf[$u]}));"
    Case buffers/slice "$p let w = z.Slice($start, $end); AssertEq(w.AsString(), ""$fragment""); w[0] = $byte; AssertEq(z[$start], $([int]$buf[$start]));"
    Case buffers/subview "$p let w = z.View().Sub($start, $end); w.Set($($u-$start), $byte); AssertEq(z[$u], $byte); AssertEq(w.Len(), $($end-$start));"
    $txt = "汉🌱$u/é$v"
    $raw = [Text.Encoding]::UTF8.GetBytes($txt)
    Case buffers/utf8 "let b: bytes = ""$txt"".AsBytes(); AssertEq(b.Len(), $($raw.Length)); AssertEq(b.AsString(), ""$txt"");"
    $hex = Hex ([byte[]]@($u,$byte,$v,255,0))
    Case buffers/binary "let b = Crypto.HexDecodeBytes(""$hex""); AssertEq(b.Len(), 5); AssertEq(b[1], $byte); AssertEq(b[3], 255); AssertEq(b[4], 0);"

    $o = "let o = Json.Order.Parse(r#""{""a.b"":$a,""a"":{""b"":$b}}""#);"
    Case ordered/literal "$o AssertEq(Json.Order.AsI64(Json.Order.Get(o, ""a.b"")), $a);"
    Case ordered/nested "$o let child = Json.Order.Get(o, ""a""); AssertEq(Json.Order.AsI64(Json.Order.Get(child, ""b"")), $b);"
    Case ordered/duplicate "let o = Json.Order.Parse(r#""{""x"":$a,""y"":0,""x"":$b}""#); AssertEq(Json.Order.Stringify(o), r#""{""x"":$b,""y"":0}""#);"
    Case ordered/delete "$o Json.Order.Remove(o, ""a.b""); Assert(!Json.Order.Has(o, ""a.b"")); AssertEq(Json.Order.Stringify(o), r#""{""a"":{""b"":$b}}""#);"
    Case ordered/replace "$o Json.Order.Set(o, ""a.b"", $b); AssertEq(Json.Order.Keys(o).Get(0), ""a.b""); AssertEq(Json.Order.AsI64(Json.Order.Get(o, ""a.b"")), $b);"
    Case ordered/escapes "let o = Json.Order.Parse(r#""{""x"":""$u\u4F60\uD83C\uDFAE$v""}""#); AssertEq(Json.Order.AsString(Json.Order.Get(o, ""x"")), ""$($u)你🎮$v"");"

    $text = ('a' * $u) + 'b' + ('a' * $v)
    $needle = 'a' * ($v+1)
    Case patterns/search "AssertEq(""$text"".IndexOf(""$needle""), $($text.IndexOf($needle,[StringComparison]::Ordinal)));"
    Case patterns/overlap "AssertEq(""$text"".Replace(""aa"", ""Z""), ""$($text.Replace('aa','Z'))"");"
    Case patterns/whitespace "AssertEq("" \t$text\r\n"".Trim(), ""$text"");"
    $payload = ('w' * $i) + '!'
    $raw = [Text.Encoding]::UTF8.GetBytes($payload)
    $digest = Hex ([Security.Cryptography.SHA256]::HashData($raw))
    Case patterns/padding "AssertEq(Crypto.Sha256(""$payload""), ""$digest"");"
    $b64 = [Convert]::ToBase64String([Text.Encoding]::UTF8.GetBytes($txt))
    Case patterns/unicode "AssertEq(Crypto.Base64Encode(""$txt""), ""$b64""); AssertEq(Crypto.Base64Decode(""$b64""), ""$txt"");"

    # End-of-month dates spanning pre-epoch, century and leap-day transitions.
    $year = @(1899,1900,1901,1969,1970,1999,2000,2001,2023,2024,2038,2099,2100,2101,2399,2400)[$u%16]
    $month = if ($u -lt 16) {2} else {12}
    $dt = [DateTimeOffset]::new($year,$month,[DateTime]::DaysInMonth($year,$month),23,59,59,[TimeSpan]::Zero).AddDays($b)
    $ms = $dt.ToUnixTimeMilliseconds()
    $p = "let dt = datetime.from_epoch_ms($ms);"
    Case calendar/weekday "$p AssertEq(dt.day_of_week(), $((([int]$dt.DayOfWeek + 6) % 7) + 1)); AssertEq(dt.day_of_year(), $($dt.DayOfYear));"
    Case calendar/midnight "$p let n = dt.plus_seconds(1); AssertEq(n.year(), $($dt.AddSeconds(1).Year)); AssertEq(n.month(), $($dt.AddSeconds(1).Month)); AssertEq(n.day(), $($dt.AddSeconds(1).Day));"
    Case calendar/format "$p AssertEq(dt.format(""yyyy-MM-dd HH:mm:ss""), ""$($dt.ToString('yyyy-MM-dd HH:mm:ss'))"");"
    Case calendar/millis "$p let n = dt.plus_millis(1001); AssertEq(n.millisecond(), 1); AssertEq(n.to_epoch_ms(), $($ms+1001));"
    Case schedule/weekdays "let z = cron.parse(""0 9 * * MON-FRI""); AssertEq(z.matches_date($year, $month, 1, 9, $v), $(BoolText ($v -eq 0 -and [int]([DateTime]::new($year,$month,1)).DayOfWeek -in 1..5)));"
    Case schedule/step "let z = cron.parse(""*/$($u+1) * * * *""); AssertEq(z.matches_date(2024, 2, 29, 12, $v), $(BoolText ($v % ($u+1) -eq 0)));"
}
$total = 0
foreach ($group in $groups.Keys) {
    $name = $group.Replace('/', '_')
    $pathParts = $group.Split('/')
    $fileStem = (($pathParts[1].Split('_') | ForEach-Object { $_.Substring(0, 1).ToUpperInvariant() + $_.Substring(1) }) -join '')
    $file = Join-Path $root "$($pathParts[0])/$fileStem.test.wang"
    $bodies = $groups[$group]
    $distinct = [Collections.Generic.HashSet[string]]::new($bodies,[StringComparer]::Ordinal)
    if ($distinct.Count -ne $bodies.Count) { throw "duplicate vector in $group" }
    $total += $bodies.Count
    $lines = @(
        '// Generated by scripts/generate-conformance.ps1. Edit the generator, not this file.'
        if ($group.StartsWith('calendar/')) { 'import datetime;' }
        if ($group.StartsWith('schedule/')) { 'import cron;' }
        for ($i = 0; $i -lt $bodies.Count; $i++) {
            $id = if ($bodies.Count -eq 1024) { '{0:D2}_{1:D2}' -f ($i -shr 5), ($i % 32) } else { $i.ToString('D3') }
            "@Test fn ${name}_$id() { $($bodies[$i]) }"
        }
    )
    $text = ($lines -join [char]10) + [char]10
    if ($Check) {
        if ([IO.File]::ReadAllText($file).ReplaceLineEndings([string][char]10) -cne $text) { throw "Stale: $file" }
    } else {
        [void][IO.Directory]::CreateDirectory([IO.Path]::GetDirectoryName($file))
        [IO.File]::WriteAllText($file, $text)
    }
}
"$($groups.Count) groups, $total cases"
