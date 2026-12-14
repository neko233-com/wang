# Windows x64：显式端序的长度字段

Foshan，基线 `c72c3cbfbcd622524c2c2dada12e22c6c1e4fc07`，冻结 CLI SHA-256 `7EBC017578CD0B508A17C92E9AC1B946E93556D3DA0D9179A599E0DE220C1BAC`。核对 CLI 内嵌的旧 utf8 源码与基线逐字节相同。新源码 SHA-256 `DD805DFD7D00230C6B6A04F86767D31F1E22D15D8D4CBCABE34089B89FF18604`。本组显式导入新 Wang 源，不代表重建发行 CLI、验证其他平台或改变宽字符串的 FFI 契约。

## 局部复验

把候选 `crates/wang-core/stdlib/utf8.wang`、`crates/wang-core/stdlib/tests/utf8.test.wang`、`examples/utf8_packet.wang` 复制到同一个隔离目录，后两个副本只将 `import utf8;` 改为 `import "utf8.wang" as utf8;`。集成后可用重建的 CLI 和原导入直接执行。

```pwsh
wang format utf8.wang --check
wang format utf8.test.wang --check
wang format utf8_packet.wang --check
wang check utf8.test.wang --json
wang test utf8.test.wang --strict -j 1
wang test utf8.test.wang --strict --native -j 1
wang run utf8_packet.wang
wang build utf8_packet.wang --no-plugins -o out
./out/utf8_packet.exe
wang build-lib utf8_packet.wang -o utf8_packet.wanglib
```

- 三份源格式通过，测试入口 wang-check/1 为 ok、零诊断。VM 与 native 各 10/10，含原标量和流式用例，新增 4 项。零跳过、零 unsupported。
- 新旧示例分别通过源码、冷归档和 PE，六次输出均为 `ff41e88cb6f09f8db5ff` 加 LF（21 字节，SHA-256 `A3CC59A748B77EC525E5472DACE59500A3333B5D9D371C28C0A1A46997FA80C6`）。
- 冷归档逐字核对两个模块的实际源码（入口、utf8），只复制单一 `.wanglib` 到新目录，从该目录执行 `wang run <name>.wanglib`。PE 核对 MZ、PE 和 AMD64 标识。
- 21 次 Wang/PE 启动均在执行前纳入私有 Windows Job，期限不超过 30 秒。日志均退出 0、活动进程数 0，按 PID 和启动时间复核无残留。仅本变更和 stdlib-utf8 做 OpenSpec strict；未跑 Cargo、全量或远程 CI。

## 独立 .NET 参考

在隔离目录用以下 pwsh 生成 `oracle.wang` 和 `expected.txt`，按上面相同方式比较源码、冷归档及 PE。22 组有效字段各核对四个方向，包括空、NUL、首尾 FEFF、FFFE、组合字符、标量边界、超过 256 码元的字段，以及 2048 个补充平面标量，覆盖所有高、低代理**单元值**，不是全部组合。另有 11 组 UTF-8 非法字段、两种端序各 8 组 UTF-16 非法字段，严格解码器独立确认拒绝。错误位置用已知合法前缀的字节数加上原输入起始位置计算，不套用 .NET 异常中可能指向后续码元的 Index。

共 88 次有效方向和 38 次拒绝。三个入口输出均逐字节匹配：60 行、69826 字节，SHA-256 `5F1530C8399A7962F666AF10682D678652391154E7DF05FDC4E38F1553C90B75`。未分配接近 int32 上限的实际缓冲，也未做并发改写试验。

```pwsh
$u8 = [Text.UTF8Encoding]::new($false, $true)
$le = [Text.UnicodeEncoding]::new($false, $false, $true)
$be = [Text.UnicodeEncoding]::new($true, $false, $true)
$source = [Text.StringBuilder]::new()
$expected = [Text.StringBuilder]::new()
$lf = [char]10
[void]$source.Append(@'
import "utf8.wang" as utf8;

fn valid_case(hex: string) {
    let src = Crypto.HexDecodeBytes("ff" + hex + "ff");
    let le = utf8.to_utf16_le(src, 1, src.Len() - 2, 8192);
    let be = utf8.to_utf16_be(src, 1, src.Len() - 2, 8192);
    Assert(le.ok && be.ok);
    let a = utf8.from_utf16_le(le.data, 0, le.data.Len(), src.Len() - 2);
    let b = utf8.from_utf16_be(be.data, 0, be.data.Len(), src.Len() - 2);
    Assert(a.ok && b.ok);
    Io.Println(Crypto.HexEncode(le.data) + ":" + Crypto.HexEncode(be.data) + ":" + Crypto.HexEncode(a.data) + ":" + Crypto.HexEncode(b.data));
}

fn malformed(result: utf8.Transcoded) {
    Assert(!result.ok && result.data.Len() == 0);
    Io.Println(result.code + ":" + ToString(result.at));
}

fn bad_case(hex: string, mode: int32) {
    let src = Crypto.HexDecodeBytes("ff" + hex + "ff");
    let n = src.Len() - 2;
    if (mode == 0) {
        malformed(utf8.to_utf16_le(src, 1, n, 0));
        malformed(utf8.to_utf16_be(src, 1, n, 0));
    } else if (mode == 1) {
        malformed(utf8.from_utf16_le(src, 1, n, 0));
    } else {
        malformed(utf8.from_utf16_be(src, 1, n, 0));
    }
}

fn main() {
'@).Append($lf)
function Hex([byte[]]$bytes) { [Convert]::ToHexString($bytes).ToLowerInvariant() }
function Valid([string]$text) {
    $wire = Hex ($u8.GetBytes($text))
    $little = $le.GetBytes($text)
    $big = $be.GetBytes($text)
    $a = Hex ($u8.GetBytes($le.GetString($little)))
    $b = Hex ($u8.GetBytes($be.GetString($big)))
    [void]$expected.Append((Hex $little)+':'+(Hex $big)+':'+$a+':'+$b).Append($lf)
    [void]$source.Append('    valid_case("'+$wire+'");').Append($lf)
}
Valid ''
Valid ([string][char]0xfeff + [char]0 + '茶🍵e' + [char]0x301 + [char]0xfffe + [char]0xfeff)
Valid ('A' * 257 + '🍵' + [char]0 + '后')
foreach ($n in 0, 1, 127, 128, 2047, 2048, 0xd7ff, 0xe000, 0xfffd, 0xfffe, 0xffff, 65536, 65537, 0x10fffe, 0x10ffff) {
    Valid ([char]::ConvertFromUtf32($n))
}
foreach ($start in 0, 256, 512, 768) {
    $text = [Text.StringBuilder]::new()
    for ($i = $start; $i -lt $start + 256; $i++) {
        [void]$text.Append([char]::ConvertFromUtf32(65536 + 1025 * $i))
        [void]$text.Append([char]::ConvertFromUtf32(65536 + 1024 * $i + 1023 - $i))
    }
    Valid $text.ToString()
}
function Malformed($encoding, [int]$mode, [string]$suffix) {
    $prefix = $encoding.GetBytes('A茶🍵')
    $wire = (Hex $prefix) + $suffix
    try {
        $null = $encoding.GetString([Convert]::FromHexString($wire))
        throw "unexpected valid input: $wire"
    } catch {
        if ($_.Exception.GetBaseException() -isnot [Text.DecoderFallbackException]) { throw }
    }
    $at = 1 + $prefix.Length
    if ($mode -eq 0) {
        [void]$expected.Append("invalid_utf8:$at").Append($lf).Append("invalid_utf8:$at").Append($lf)
    } else {
        [void]$expected.Append("invalid_utf16:$at").Append($lf)
    }
    [void]$source.Append('    bad_case("'+$wire+'", '+$mode+');').Append($lf)
}
foreach ($s in '80','c080','df','e09fbf','eda080','e18061','f08fbfbf','f4908080','f5808080','f09080','ff') { Malformed $u8 0 $s }
foreach ($s in 'aa','00dc','ffdf','00d8','ffdbff','00d800d8','ffdb00e0','00d80000') { Malformed $le 1 $s }
foreach ($s in 'aa','dc00','dfff','d800','dbffdf','d800d800','dbffe000','d8000000') { Malformed $be 2 $s }
[void]$source.Append('}').Append($lf)
[IO.File]::WriteAllText((Join-Path $PWD 'oracle.wang'), $source.ToString(), $u8)
[IO.File]::WriteAllText((Join-Path $PWD 'expected.txt'), $expected.ToString(), $u8)
(Get-FileHash ./expected.txt).Hash
```
