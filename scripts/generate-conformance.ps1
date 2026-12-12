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
foreach ($group in $groups.Keys) {
    $name = $group.Replace('/', '_')
    $file = Join-Path $root "$group.test.wang"
    $bodies = $groups[$group]
    if (($bodies | Sort-Object -CaseSensitive -Unique).Count -ne 256) { throw "duplicate vector in $group" }
    $lines = @(
        '// Generated by scripts/generate-conformance.ps1. Edit the generator, not this file.'
        if ($group.StartsWith('calendar/')) { 'import datetime;' }
        for ($i = 0; $i -lt $bodies.Count; $i++) {
            $id = $i.ToString('D3')
            "@test fn ${name}_$id() { $($bodies[$i]) }"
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
"$($groups.Count) groups, $($groups.Count * 256) cases"
