# Windows x64 定向对照方案

使用同一份已构建、含当前 soa 与 binary 的默认 CLI，全程不需要再次构建编译器。以下是输入和判据，不是已通过的记录。每个 CLI 和 PE 启动前加入独立、带期限的 Windows Job，留存原始输出和退出码，确认活动进程数归零。不在其他平台静默跳过。

1. 在空目录中保留普通 `import soa;`，复制 `crates/wang-core/stdlib/tests/soa.test.wang` 到 `soa.test.wang`，执行 `wang test soa.test.wang --strict -j 1` 和 `wang test soa.test.wang --native --strict -j 1`。两端都要求 16/16、无跳过或 unsupported。
2. 将 `examples/soa.wang` 原样复制为 `main.wang`。再用下方的批量样本作为另一个 `main.wang`。两者在不同空目录中各执行一次 `wang run main.wang`、`wang build-lib main.wang -o app.wanglib` 和 `wang build main.wang --no-plugins -o native`。检查归档 ABI 2 与实际内嵌的入口、soa、binary 源码；核对 `wang.pack.json` 中的 `bin-aot`、PE 自链接记录和 x64 镜像。
3. 移除各自临时入口副本后只复制归档到独立空目录，以独立 Wang home 执行 `wang run app.wanglib`。执行第 2 步生成的真实 PE。三种模式均要求退出零和无应用 stderr（归档只允许原安装提示）。源码 VM、冷归档和 PE 分别与参考字节比较，不标准化行尾。
4. 粒子程序仍输出 `int32x4(10, 11, 12, 13)` 与 `14` 两行，LF 共 27 字节，SHA-256 `C3261744537DAA476D6E26BF00CE8DA6B5C18E28A50EEBDCF45AFCD1591CD9B5`。批量样本逐行报告行数、方向、目标编号、同键上下界和闭区间对应的半开槽范围。14 种长度 × 两个方向 × 12 组查询，共 336 行，另检查查询前后所有列和窗口外字节完全一致。

## 批量消费程序

```wang
import soa;

fn sample(n: int32, mode: int32) {
    let keys: [int32] = [-2147483648, 3, -1, 2147483647, 0, 3, -1, -2147483648, 8, 2147483647, 42, -7, 1, 0, 42, 7];
    let lows: [int32] = [-2147483648, -2147483648, -8, -7, -1, 0, 1, 2, 4, 8, 9, 2147483647];
    let highs: [int32] = [-2147483648, 2147483647, -8, 3, -1, 0, 2, 3, 7, 8, 41, 2147483647];
    let descending = mode == 1;
    let start = n % 3 + 1;
    let t = soa.int32_table(n + start + 1, 3);
    Assert(t.try_fill(1, 0, t.rows, -77));
    Assert(t.try_fill(2, 0, t.rows, 123));
    var i: int32 = 0;
    while (i < n) {
        t.set(0, start + i, keys[(i * 5 + n) % 16]);
        i += 1;
    }
    Assert(t.try_order_rows(1, 0, start, n, descending));
    let before = t.data.Slice(0, t.data.Len());
    Assert(t.is_ordered_rows(1, 0, start, n, descending));
    var q: int32 = 0;
    while (q < lows.Len()) {
        let lo = t.lower_bound(1, 0, start, n, descending, lows[q]);
        let hi = t.upper_bound(1, 0, start, n, descending, lows[q]);
        let band = t.ordered_range(1, 0, start, n, descending, lows[q], highs[q]);
        let first = band.start_slot;
        let past = band.end_slot;
        Io.Println("{n}:{mode}:{q}:{lo}:{hi}:{first}:{past}");
        q += 1;
    }
    AssertEq(t.data, before);
}

fn main() {
    let counts: [int32] = [0, 1, 2, 3, 4, 7, 8, 9, 15, 16, 17, 31, 32, 33];
    var i: int32 = 0;
    while (i < counts.Len()) {
        sample(counts[i], 0);
        sample(counts[i], 1);
        i += 1;
    }
}
```

## 不排序的独立参考

遍历原始实体行，根据严格在目标之前、目标相等、严格在键区间之前、区间内四种计数求绝对槽号，不调用 Wang，也不做排序或二分。以下 pwsh 生成原始 LF 参考字节 `$expected`。

```pwsh
$pool = [int[]]@([int]::MinValue,3,-1,[int]::MaxValue,0,3,-1,[int]::MinValue,8,[int]::MaxValue,42,-7,1,0,42,7)
$lows = [int[]]@([int]::MinValue,[int]::MinValue,-8,-7,-1,0,1,2,4,8,9,[int]::MaxValue)
$highs = [int[]]@([int]::MinValue,[int]::MaxValue,-8,3,-1,0,2,3,7,8,41,[int]::MaxValue)
$reference = [Text.StringBuilder]::new()
foreach ($n in 0,1,2,3,4,7,8,9,15,16,17,31,32,33) {
    $start = $n % 3 + 1
    foreach ($mode in 0,1) {
        for ($q = 0; $q -lt $lows.Count; ++$q) {
            $a = $lows[$q]
            $b = $highs[$q]
            $lower = $start
            $first = $start
            $ties = 0
            $inside = 0
            for ($i = 0; $i -lt $n; ++$i) {
                $x = $pool[($i * 5 + $n) % 16]
                if ($mode -eq 0) {
                    if ($x -lt $a) { ++$lower; ++$first }
                } else {
                    if ($x -gt $a) { ++$lower }
                    if ($x -gt $b) { ++$first }
                }
                if ($x -eq $a) { ++$ties }
                if ($x -ge $a -and $x -le $b) { ++$inside }
            }
            $line = @($n, $mode, $q, $lower, ($lower + $ties), $first, ($first + $inside)) -join ':'
            [void]$reference.Append($line).Append([char]10)
        }
    }
}
$expected = [Text.Encoding]::ASCII.GetBytes($reference.ToString())
```
