# Windows x64：稳定的 SoA 行索引

Foshan，基线 `2aafd4c8f1239ae953714a8d98239023e372d44e`，冻结 CLI SHA-256 `45F45F4FAB7F5AEE51A25D603DD1300E283661C03FFCFF7548844BA41558A69D`。核对其中嵌入的旧 soa 和 binary 与基线逐字节一致。候选 soa 源码 SHA-256 `0B0FA4E0B6DF49438B797DA6011028553524D4C82377B49E4BE2039A7CA18C97`。本组只验证纯 Wang 算法和实际示例，不是发行 CLI、帧性能、运行时分配或跨平台验收。

## 局部复验

在隔离目录将 `crates/wang-core/stdlib/soa.wang` 复制为 `soa_impl.wang`，避免与同名示例冲突。将 `crates/wang-core/stdlib/tests/soa.test.wang` 和 `examples/soa.wang` 复制到该目录，仅在两个副本中把 `import soa;` 改为 `import "soa_impl.wang" as soa;`。binary 沿用同版内嵌源码。集成后可用重建的 CLI 和原始导入直接运行。

```pwsh
wang format soa_impl.wang --check
wang format soa.test.wang --check
wang format soa.wang --check
wang check soa.test.wang --json
wang test soa.test.wang --strict -j 1
wang test soa.test.wang --strict --native -j 1
wang run soa.wang
wang build soa.wang --no-plugins -o out
./out/soa.exe
wang build-lib soa.wang -o soa.wanglib
```

- 三份仓库源格式通过，测试入口 wang-check/1 为 ok、零诊断。VM 与 native 各 11/11，包含 4 项新增测试，零跳过、零 unsupported。
- 旧示例和增加绘制索引断言的新示例各自通过源码、冷包和 PE。六份输出均为 `int32x4(10, 11, 12, 13)` 与 `14` 两行（LF，27 字节，SHA-256 `C3261744537DAA476D6E26BF00CE8DA6B5C18E28A50EEBDCF45AFCD1591CD9B5`）。没有改动万帧回放。
- 冷归档核对入口、soa 和 binary 三份模块源码，仅复制单一 `.wanglib` 至新建空目录，从该目录使用 `wang run <name>.wanglib` 运行。原生产物检查 MZ、PE 和 AMD64 标识。
- 21 次 Wang/PE 启动均在执行前纳入私有 Windows Job，期限不超过 30 秒；所有日志均退出 0、活动进程数 0，按 PID 和启动时间复核无残留。仅本变更和 soa 做 OpenSpec strict，未跑 Cargo、整仓或远程 CI。

## 独立稳定排序对照

将以下内容保存为 `oracle.wang`，按示例相同方式运行源码、冷归档和 PE。16 种行数覆盖空窗口、单行、完整与不完整堆层；每种行数检查递增、递减、全相等和含极值重复键四种输入，各跑两个方向，总计 128 份三列完整表。与 .NET LINQ 稳定排序对照，除 1512 个索引外也核对每个窗口前后、键列和负载列的原始字节。三端输出均匹配：128 行、45632 字节、SHA-256 `A1240C64DAA2D4CF792449F978DAFF5872171F70A0D6EB08726E8CACA926BA30`。

```wang
import "soa_impl.wang" as soa;

fn sample(n: int32, kind: int32) {
    let t = soa.int32_table(n + 3, 3);
    Assert(t.try_fill(1, 0, n + 3, -77));
    var i: int32 = 0;
    while (i < n + 3) {
        var key = i;
        if (kind == 1) {
            key = -i;
        } else if (kind == 2) {
            key = 42;
        } else if (kind == 3) {
            key = (i * 37 + i * i) % 11 - 5;
            if (i % 7 == 2) { key = -2147483648; }
            if (i % 7 == 3) { key = 2147483647; }
        }
        t.set(0, i, key);
        t.set(2, i, 9 - 3 * i);
        i += 1;
    }
    Assert(t.try_order_rows(1, 0, 2, n, false));
    Io.Println(Crypto.HexEncode(t.data));
    Assert(t.try_order_rows(1, 0, 2, n, true));
    Io.Println(Crypto.HexEncode(t.data));
}

fn main() {
    let counts: [int32] = [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 15, 16, 17, 31, 32, 33];
    var i: int32 = 0;
    while (i < counts.Len()) {
        var kind: int32 = 0;
        while (kind < 4) {
            sample(counts[i], kind);
            kind += 1;
        }
        i += 1;
    }
}
```

在相同的隔离目录用以下 pwsh 生成 `expected.txt`，与各端 stdout 逐字节比较。参考实现只按键做稳定排序，不显式增加第二排序键，不调用 Wang。

```pwsh
$expected = [Text.StringBuilder]::new()
foreach ($n in 0,1,2,3,4,5,6,7,8,9,15,16,17,31,32,33) {
    foreach ($kind in 0..3) {
        $rows = $n + 3
        $keys = [int[]]::new($rows)
        $payload = [int[]]::new($rows)
        for ($i = 0; $i -lt $rows; ++$i) {
            $keys[$i] = switch ($kind) {
                0 { $i }
                1 { -$i }
                2 { 42 }
                3 {
                    if ($i % 7 -eq 2) { [int]::MinValue }
                    elseif ($i % 7 -eq 3) { [int]::MaxValue }
                    else { ($i * 37 + $i * $i) % 11 - 5 }
                }
            }
            $payload[$i] = 9 - 3 * $i
        }
        foreach ($reverse in $false, $true) {
            $index = [int[]]::new($rows)
            [Array]::Fill[int]($index, -77)
            $original = [Linq.Enumerable]::Range(2, $n)
            $keyFor = [Func[int,int]]{ param($row) $keys[$row] }
            if ($reverse) {
                $order = [Linq.Enumerable]::OrderByDescending[int,int]($original, $keyFor)
            } else {
                $order = [Linq.Enumerable]::OrderBy[int,int]($original, $keyFor)
            }
            $j = 2
            foreach ($row in $order) { $index[$j++] = $row }
            if ($j -ne $n + 2) { throw 'lost row' }
            foreach ($word in ($keys + $index + $payload)) {
                $bytes = [BitConverter]::GetBytes([int]$word)
                if (![BitConverter]::IsLittleEndian) { [Array]::Reverse($bytes) }
                [void]$expected.Append([Convert]::ToHexString($bytes).ToLowerInvariant())
            }
            [void]$expected.Append([char]10)
        }
    }
}
[IO.File]::WriteAllText((Join-Path $PWD 'expected.txt'), $expected.ToString(), [Text.UTF8Encoding]::new($false))
(Get-FileHash ./expected.txt).Hash
```
