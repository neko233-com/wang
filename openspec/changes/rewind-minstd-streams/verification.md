# Bounded Windows x64 replay verification

Base `65a32b70d7095a1fe9aff63f1484172c69761a02`, candidate minstd SHA-256 `A7C1B97CC4784179912997109C3AEA75429E5A210D67186B03B2AE11B130D026`. The frozen Windows CLI (`37891B5767C59772F52B40C3C5AB7148EAFE8330DF018CA25843023FFE95455F`) contains the old minstd source, verified byte for byte. It was **not** rebuilt for this isolated run. Temporary copies of the candidate demo and tests changed only `import minstd;` to `import "minstd.wang" as minstd;` alongside the exact candidate module. Both new archives contained only the expected entry and this exact module. The normal import requires a CLI built with the new module.

## Observations

- Old spawn example: source VM, cold archive and real PE agreed. New example: same three paths, unchanged 13 bytes `641\n1003\n221\n` (SHA-256 `549A0E9B44832683626FCEB2960BA2AA91C2DA56342634A78D084F271C55B4CB`). It also backed up from the second result and reproduced both spawn records.
- All 10 focused tests passed on the VM and native backend, with zero skipped, failed or unsupported. The checker accepted both jump directions and their shared helper with the declared scalar effects. No claim about runtime process allocation or loop latency.
- 64 distinct valid states × 16 raw distances, including zero, one period, above 2^53 and INT64_MAX. Both directions agreed with independent .NET BigInteger forward powers; each case also inverted both jumps in Wang. Source, isolated archive and Win64 PE matched the 1024-line, 40016-byte reference, SHA-256 `984B5CC9534DCB1ECFE2065674AF9384A098AC767880BCA9D190EE930E22B826`.
- Wang format checks for the three files, `wang check` JSON and both scoped strict specs passed. Each Wang launch entered an owned Job before execution, with deadlines up to 30 seconds. All 21 receipts reported zero active children. No full suite, other platform, engine or release verification.

## Reproduction

Use pwsh in the repo with a matching CLI. Run commands under owned process-tree deadlines. Keep generated files in a fresh scratch directory. Generate the independent oracle with only positive powers of the original multiplier; explicitly check the cycle identity before using its complementary exponent.

```powershell
$v2 = (New-Item -ItemType Directory -Path "target/minstd-$([guid]::NewGuid().ToString('N'))").FullName
Copy-Item -LiteralPath crates/wang-core/stdlib/minstd.wang -Destination $v2
foreach ($file in 'crates/wang-core/stdlib/tests/minstd.test.wang','examples/replay_spawns.wang') {
    $text = [IO.File]::ReadAllText((Resolve-Path $file)).Replace('import minstd;', 'import "minstd.wang" as minstd;')
    [IO.File]::WriteAllText((Join-Path $v2 (Split-Path $file -Leaf)), $text, [Text.UTF8Encoding]::new($false))
}
$m=[bigint]2147483647
$period=$m-1
if([bigint]::ModPow(48271,$period,$m) -ne 1){ throw 'bad period' }
$distances=[long[]]@(0,1,2,3,4,63,64,65,10000,2147483645,2147483646,2147483647,4294967296,9007199254740993,9223372036854775680,9223372036854775807)
$out=[Text.StringBuilder]::new()
$source=[Text.StringBuilder]::new()
[void]$source.AppendLine('import "minstd.wang" as minstd;')
[void]$source.AppendLine('fn pair(state: int64, draws: int64) {')
[void]$source.AppendLine('    let before = minstd.rewind(state, draws);')
[void]$source.AppendLine('    let after = minstd.advance(state, draws);')
[void]$source.AppendLine('    AssertEq(minstd.advance(before, draws), state);')
[void]$source.AppendLine('    AssertEq(minstd.rewind(after, draws), state);')
[void]$source.AppendLine('    Io.Println("{state}:{draws}:{before}:{after}");')
[void]$source.AppendLine('}')
[void]$source.AppendLine('fn sample(state: int64) {')
foreach($n in $distances){[void]$source.AppendLine("    pair(state, $n);")}
[void]$source.AppendLine('}')
[void]$source.AppendLine('fn main() {')
for($i=0;$i -lt 64;$i++){
    $s=if($i -eq 0){[bigint]1}elseif($i -eq 1){$period}else{1+(([bigint]$i*15485863+32452843)%147483647)+(($i%14)*147483647)}
    if($s -lt 1 -or $s -gt $period){throw "bad state $s"}
    [void]$source.AppendLine("    sample($s);")
    foreach($n in $distances){
        $back=($period-([bigint]$n%$period))%$period
        $previous=[bigint]$s*[bigint]::ModPow(48271,$back,$m)%$m
        $next=[bigint]$s*[bigint]::ModPow(48271,[bigint]$n,$m)%$m
        [void]$out.Append(('{0}:{1}:{2}:{3}' -f $s,$n,$previous,$next)).Append([char]10)
    }
}
[void]$source.AppendLine('}')
[IO.File]::WriteAllText("$v2/oracle.wang",$source.ToString().Replace("`r`n","`n"),[Text.UTF8Encoding]::new($false))
[IO.File]::WriteAllText("$v2/expected.txt",$out.ToString(),[Text.UTF8Encoding]::new($false))
(Get-FileHash "$v2/expected.txt").Hash
wang check "$v2/minstd.test.wang" --json
wang test "$v2/minstd.test.wang" --strict -j 1
wang test "$v2/minstd.test.wang" --strict --native -j 1
foreach ($n in 'oracle','replay_spawns') {
    wang run "$v2/$n.wang"
    wang build "$v2/$n.wang" --no-plugins -o "$v2/bin-$n"
    & "$v2/bin-$n/$n.exe"
    wang build-lib "$v2/$n.wang" -o "$v2/$n.wanglib"
    $cold = New-Item -ItemType Directory -Path "$v2/only-$n"
    Copy-Item -LiteralPath "$v2/$n.wanglib" -Destination $cold
    Push-Location $cold
    try { wang run "./$n.wanglib" } finally { Pop-Location }
}
```

Check successful exits and the raw UTF-8 stdout hashes above; no sidecar, extra modules or source files belong in the cold directory. Use a clean CLI with the updated built-in module to repeat against the repository's unmodified imports.

## Integrated normal import, Foshan Windows x64

Source `f670e8fa55ad8898233d4e5ca322d2ceb4183d3f`. The default CLI was built once via `cargo build --locked --offline -j 2 -p wang-cli` (dev/test debug = 0; Wang opt-ins and `WANG_AOT_CC` absent). CLI SHA-256: `B9A9F8967A1C8B661E52CC84E943E855B2CAA41D3FA162359636F2840603AE17`. The four x64 Windows runtime COFF inputs were byte-identical to W28 before and after the build; none was regenerated.

The repository test file and demo were used unchanged. In the oracle above, substitute only `import minstd;` for the first line; do not copy a sibling minstd file. Run the following with the integrated CLI, and repeat the previous source, self-linked PE and isolated archive commands for those two entries:

```powershell
wang test crates/wang-core/stdlib/tests/minstd.test.wang --strict -j 1
wang test crates/wang-core/stdlib/tests/minstd.test.wang --strict --native -j 1
```

Both test modes passed 10/10. Each demo/oracle run used a fresh process. Each ABI 2 cold directory held only the corresponding self-built archive. Each archive held exactly the entry and `deps/pkg0/minstd.wang`; their sources were checked against the two inputs. Both plugin-free pack reports identified `bin-aot`, the retained PE runtime and the MSVC x64 triple. The binaries had AMD64 PE headers and ran directly. These are hashes of the actual artifacts, not a promise of reproducible build bytes at other paths.

| Entry | Win64 PE SHA-256 | Cold archive SHA-256 |
|---|---|---|
| replay_spawns | `E1FDFAFE85C0A73BB0AFF27A12DE4F8283F02476D599513BFE1D9B91079829D3` | `3C18E58EA7D0A86A5735E1E3555F754A4F842C6603EEAC14E267874EC3E416AF` |
| oracle | `B229000AF2DE89C069ACB5F628A702E1240FA15F14E5B376877F8C0ED038BBCB` | `572386843C8601301FA47997948FE1C6973F9A066570FC31D80FF5CDA36B002D` |

All three paths matched each raw stdout digest above: `641\n1003\n221\n` (13 bytes), and the independent 1,024-row reference (40,016 bytes, from `1:0:1:1` through `1155545860:9223372036854775807:375822090:1324597353`). The integration group used 13 suspended-start private Windows Jobs: one CLI build (120 s deadline), two test modes, and five commands per entry (30 s each). All were waited, exited 0, and had zero active descendants before disposal. These receipts are separate from the isolated run above.
