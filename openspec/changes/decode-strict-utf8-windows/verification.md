# Windows x64: strict byte windows to CSV text

Base `f670e8fa55ad8898233d4e5ca322d2ceb4183d3f`. The frozen base CLI (`B9A9F8967A1C8B661E52CC84E943E855B2CAA41D3FA162359636F2840603AE17`) was not rebuilt here. The isolated test copy imports the local candidate `utf8.wang` (SHA-256 `79E310676EC4162C93930515085920588741BB921AEFA4A5B92AF0C75FAF8716`); the built-in csvstream text matches the checkout exactly. The new module appends to the previous implementation without changing Validator. Ordinary built-in import needs a CLI rebuilt with this module.

## Results

- Two format checks, check JSON and both scoped strict specs passed. The focused `utf8_stream.test.wang` group passed 8/8 in the source VM and 8/8 in native, without skips, failures or unsupported cases. It includes one-byte-at-a-time input to the existing CSV reader, retries, byte ownership, first-error preservation, empty and terminal behavior.
- Independent .NET strict UTF-8: 24 byte strings, every two-way cut including empty windows. Of 219 cases, 143 were valid and 76 malformed or truncated. For each call, including finish, compare either the UTF-8 hex of the completed text or the first bad logical byte position. The 74 cuts in the gameplay CSV also checked quoted fields, duplicate quotes, CRLF, trailing empty data, BOM, CJK and supplementary text against explicit expected fields.
- Source VM, self-linked AMD64 PE (`bin-aot`, PE runtime, no compiler override) and isolated VM archive all matched: 14485 stdout bytes, 219 lines, SHA-256 `920EBCDCD4C11D29F36649462DB2D2A06008881E5378EDBB7E60211F72FEAF7B`. The archive contained only the exact entry, utf8 and csvstream sources. The cold run started with only the archive, without source or sidecar.
- Ten owned Windows Job receipts, all at zero active processes after completion. The longest allowed command deadline was 30 seconds. No full suite, platform beyond Windows x64, file-stream change or allocation claim. Extreme accumulator and output overflow guards were reviewed arithmetically, not exercised with multi-gigabyte buffers.

## Reproduction

In a fresh scratch directory `$v2`, save the following Wang fragment as `support.txt` (the generator below appends main). Run from the repo in pwsh with the matching CLI and an owned deadline for each child.

```wang
import "utf8.wang" as utf8;
import csvstream;

fn tag(part: utf8.Decoded) -> string {
    if (!part.ok) {
        AssertEq(part.text, "");
        AssertEq(part.code, "invalid_utf8");
        return "!" + ToString(part.at);
    }
    AssertEq(part.code, "");
    AssertEq(part.at, -1);
    return "+" + Crypto.HexEncode(part.text.AsBytes());
}

fn append_rows(rows: List<string>, batch: csvstream.Batch) {
    Assert(batch.ok);
    var i: int32 = 0;
    while (i < batch.rows.Len()) {
        rows.Push(batch.rows.Get(i).fields.Join("|"));
        i += 1;
    }
}

fn cuts(hex: string, gameplay: bool) {
    let bytes_in = Crypto.HexDecodeBytes("ff" + hex + "ff");
    let n = bytes_in.Len() - 2;
    var cut: int32 = 0;
    while (cut <= n) {
        let d = utf8.decoder();
        let a = d.feed_window(bytes_in, 1, cut, cut);
        let b = d.feed_window(bytes_in, 1 + cut, n - cut, n - cut);
        let c = d.finish();
        if (gameplay) {
            Assert(a.ok && b.ok && c.ok);
            let reader = csvstream.reader(",", 4, 100, 2);
            let rows: List<string> = List.New();
            append_rows(rows, reader.feed(a.text));
            append_rows(rows, reader.feed(b.text));
            append_rows(rows, reader.finish());
            AssertEq(rows.Len(), 2);
            AssertEq(rows.Get(0), "0001|Village, east|Report \"ready\"\r\nbring map|");
            AssertEq(rows.Get(1), "0020|林地|🧾");
        }
        Io.Println(tag(a) + "/" + tag(b) + "/" + tag(c));
        cut += 1;
    }
}
```

The complete strict decode supplies the absolute lead index; a separate stateful decoder determines **which** of the two blocks or the final flush fails. Text is rendered as hex, so an embedded zero is not a terminator.

```powershell
$test = 'crates/wang-core/stdlib/tests/utf8_stream.test.wang'
Copy-Item -LiteralPath crates/wang-core/stdlib/utf8.wang -Destination $v2
$bound = [IO.File]::ReadAllText((Resolve-Path $test)).Replace('import utf8;', 'import "utf8.wang" as utf8;')
[IO.File]::WriteAllText("$v2/utf8_stream.test.wang", $bound, [Text.UTF8Encoding]::new($false))
$support = [IO.File]::ReadAllText("$v2/support.txt").TrimEnd()
$strict=[Text.UTF8Encoding]::new($false,$true)
$game=[string][char]0xfeff+'0001,"Village, east","Report ""ready""'+"`r`n"+'bring map",'+("`r`n0020,林地,🧾`n")
$gameHex=[Convert]::ToHexString($strict.GetBytes($game)).ToLowerInvariant()
$cases=@('', '00','efbbbf0041efbbbf', '61626365cc81', '7fc280dfbfe0a080ed9fbfee8080efbfbff0908080f48fbfbf',
         '41e88cb6f09f8db500','f0908080f0908080e0a0807f00', $gameHex,
         '80','61c080','6162ff','61e09f80','61eda080','61f0808080','61f4908080','41e88cb642eda080',
         '6162f09f41','41e228a1','e88cb6c2','00e8','61e88c','61f0','61f09f','61f09f8d')
$result=[Text.StringBuilder]::new()
$source=[Text.StringBuilder]::new()
[void]$source.AppendLine($support).AppendLine('fn main() {')
$valid=0; $invalid=0; $csvCuts=0
foreach($hex in $cases){
    $data=[Convert]::FromHexString($hex)
    $isCsv=($hex -eq $gameHex)
    [void]$source.AppendLine(('    cuts("{0}", {1});' -f $hex,$isCsv.ToString().ToLowerInvariant()))
    $errorAt=-1
    try{[void]$strict.GetString($data)}catch [Text.DecoderFallbackException]{$errorAt=$_.Exception.GetBaseException().Index}
    for($cut=0;$cut -le $data.Length;$cut++){
        if($errorAt -lt 0){$valid++}else{$invalid++}
        if($isCsv){$csvCuts++}
        $d=$strict.GetDecoder()
        $chars=[char[]]::new($data.Length+2)
        $failed=$false
        $parts=foreach($j in 0..2){
            if($failed){'!'+$errorAt;continue}
            $at=@(0,$cut,$data.Length)[$j]
            $length=@($cut,($data.Length-$cut),0)[$j]
            try{
                $written=$d.GetChars($data,$at,$length,$chars,0,($j -eq 2))
                '+'+[Convert]::ToHexString($strict.GetBytes([string]::new($chars,0,$written))).ToLowerInvariant()
            }catch [Text.DecoderFallbackException]{
                if($errorAt -lt 0){throw 'incremental and complete strict UTF-8 disagree'}
                $failed=$true
                '!'+$errorAt
            }
        }
        if($failed -ne ($errorAt -ge 0)){throw 'incremental classification mismatch'}
        [void]$result.Append(($parts -join '/')).Append([char]10)
    }
}
[void]$source.AppendLine('}')
[IO.File]::WriteAllText("$v2/oracle.wang",$source.ToString().Replace("`r`n","`n"),[Text.UTF8Encoding]::new($false))
[IO.File]::WriteAllText("$v2/expected.txt",$result.ToString(),[Text.UTF8Encoding]::new($false))
"cases $($cases.Count) valid=$valid invalid=$invalid csv=$csvCuts digest=$((Get-FileHash "$v2/expected.txt").Hash)"
wang check "$v2/utf8_stream.test.wang" --json
wang test "$v2/utf8_stream.test.wang" --strict -j 1
wang test "$v2/utf8_stream.test.wang" --strict --native -j 1
wang run "$v2/oracle.wang"
wang build "$v2/oracle.wang" --no-plugins -o "$v2/bin"
& "$v2/bin/oracle.exe"
wang build-lib "$v2/oracle.wang" -o "$v2/oracle.wanglib"
$cold = New-Item -ItemType Directory -Path "$v2/only-oracle"
Copy-Item -LiteralPath "$v2/oracle.wanglib" -Destination $cold
Push-Location $cold
try { wang run ./oracle.wanglib } finally { Pop-Location }
```

Require successful exits and compare raw stdout of each oracle run to `expected.txt`. For built-in integration with a new CLI, use the original test and change the first import in the private oracle to `import utf8;` instead of binding a local module.

## Integrated default CLI: normal imports

Source `a654bbe340651920466da83fe989ff5a3161c036`, CLI SHA-256 `B67EC164001A1A44257377CE351A2D690C650DCF9B3F8838F8155FB9958720E6`. The [shared build receipt](../preserve-interpolated-literal-spans/verification.md) covers the default Windows x64 configuration. The test in the repository uses ordinary `import utf8;` and `import csvstream;`. Both `wang test crates/wang-core/stdlib/tests/utf8_stream.test.wang --strict -j 1` and its `--native` counterpart passed 8/8 without skips or unsupported tests.

The independent oracle above changed only its first import to `import utf8;`. Its isolated source directory started with just `oracle.wang` (SHA-256 `CB12ED220D7C7B2528840AC22BD914E69146B6745270994BF44289AA5CD41C59`). The existing 219-row reference was reused. Raw stdout on each path exactly matched all 14,485 bytes, SHA-256 `920EBCDCD4C11D29F36649462DB2D2A06008881E5378EDBB7E60211F72FEAF7B`:

- Source VM with the two built-in modules.
- Self-linked `bin-aot` AMD64 PE, `x86_64-pc-windows-msvc`, PE runtime and no plugins; executable SHA-256 `AE5DF32BD02F4B68E7836C367E89B7D74497AC9F51F0DD24CAEB16E7124EABE3`.
- Fresh ABI 2 archive SHA-256 `5636C9F9EC1BC7459BC50252E79E8A8E8F8E4A019BE7903FEF4E3353FC184974`. Before loading, the entry and both embedded library sources were matched to their exact texts. Only the archive was copied into the empty cold directory. The installation notice was on stderr.

Seven additional integration commands (two tests, three executions, two builds) had individual 30 s Job deadlines; all exited 0, were waited and had zero active descendants. These are included in the integrated 17, separate from the original ten isolated commands.
