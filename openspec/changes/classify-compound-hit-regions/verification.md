# Windows x64：多环地图点选

Foshan，基线 `2f2035d7a2b35281cc4a149f8114dab059353811`，冻结 CLI SHA-256 `3E2B4BC2E49708A934E60C0CAB7E209CACCD4A109BDEDCA79B3E8D5E70FEDE81`。逐字节核对 CLI 内嵌的旧 hit2d、soa 和 binary。新 hit2d 源码 SHA-256 `8A50D84382056427B8D2E6FF2CD3BB8698854B60E41A1FA3787A854AA6518453`。本组是显式导入新 Wang 源的本机局部证据，不代表重建发行 CLI 或其他平台验收。

## 单轮廓对照

在旧版 `hit2d.wang` 旁运行以下探针。VM 与 PE 都输出 2、1。旧接口没有出错：它只接受一个轮廓。把两环拼接会将 (1,10) 误当作墙；只传外环会把院内 (6,6) 当作地面。新版示例按两环传入相同坐标，分别断言 1、0。

```wang
import "hit2d.wang" as hit2d;
import soa;

fn main() {
    let map = soa.int32_table(8, 2);
    let x: [int32] = [0, 12, 12, 0, 4, 8, 8, 4];
    let y: [int32] = [0, 0, 12, 12, 4, 4, 8, 8];
    var i: int32 = 0;
    while (i < 8) {
        map.set(0, i, x[i]);
        map.set(1, i, y[i]);
        i += 1;
    }
    Io.Println(hit2d.locate(map, 0, 1, 0, 8, 8, hit2d.point(1, 10)));
    Io.Println(hit2d.locate(map, 0, 1, 0, 4, 4, hit2d.point(6, 6)));
}
```

## 局部复验

把候选 `crates/wang-core/stdlib/hit2d.wang`、`crates/wang-core/stdlib/tests/hit2d.test.wang`、`examples/select_region.wang` 复制到同一个隔离目录，后两个副本只将 `import hit2d;` 改为 `import "hit2d.wang" as hit2d;`。soa 和 binary 仍用 CLI 内置的同版源码。集成后可用重建的 CLI 和原导入直接执行。

```pwsh
wang format hit2d.wang --check
wang format hit2d.test.wang --check
wang format select_region.wang --check
wang check hit2d.test.wang --json
wang test hit2d.test.wang --strict -j 1
wang test hit2d.test.wang --strict --native -j 1
wang run select_region.wang
wang build select_region.wang --no-plugins -o out
./out/select_region.exe
wang build-lib select_region.wang -o select_region.wanglib
```

- 三份仓库源格式通过。测试入口 wang-check/1 为 ok、零诊断，VM 12/12，native 12/12，新增 5 项，零跳过、零 unsupported。
- 新旧示例分别通过源码、冷归档和 PE，六份输出均为 1、2、0 三行（LF，6 字节，SHA-256 `EB2D5F8F8C44EE8003788B7C37279CDB86CC3800280103F8A9B5DB8C0B15BC2D`）。
- 冷归档逐一核对四份模块源码（入口、hit2d、soa、binary），仅复制单一 `.wanglib` 到新目录，从该目录执行 `wang run <name>.wanglib`。PE 检查 MZ、PE 和 AMD64 标识。
- 24 次 Wang/PE 启动均在执行前纳入私有 Windows Job，期限不超过 30 秒，日志均退出 0、活动进程数 0，按 PID 和启动时间复核无残留。仅本变更和 stdlib-hit2d 做 OpenSpec strict；未跑 Cargo、整仓或远程 CI。

## 独立整数参考

将下列 `oracle.wang` 放在候选目录，按示例相同方式执行源码、冷归档和 PE。10 组 17×17 网格与 3 组 11×11 极值网格，共 3253 次查询。包含独立环、内院、岛、反向重排、重叠、重合、退化、自交、不等长轮廓和逼近共线的极值三角形。外部 1757、内部 811、边界 685。三端逐字节匹配独立大整数参考：203 行，3456 字节，SHA-256 `47C2B2588F6651ECBDEF4DB06235A29E97667329C71038DDD286F0921AECED30`。

```wang
import "hit2d.wang" as hit2d;
import soa;

fn scan(xs: [int32], ys: [int32], sizes: [int32], coords: [int32]) {
    let table = soa.int32_table(xs.Len() + 2, 3);
    var i: int32 = 0;
    while (i < xs.Len()) {
        table.set(2, i + 1, xs[i]);
        table.set(0, i + 1, ys[i]);
        i += 1;
    }
    var j: int32 = 0;
    while (j < coords.Len()) {
        var row = "";
        i = 0;
        while (i < coords.Len()) {
            let point = hit2d.point(coords[i], coords[j]);
            let hit = hit2d.locate_rings(table, 2, 0, 1, xs.Len(), sizes, xs.Len(), point);
            row += ToString(hit);
            i += 1;
        }
        Io.Println(row);
        j += 1;
    }
}

fn main() {
    let grid: [int32] = [-2, -1, 0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14];
    let edges: [int32] = [-2147483648, -2147483647, -2, -1, 0, 1, 2, 6, 2147483645, 2147483646, 2147483647];
    scan([0, 12, 12, 0], [0, 0, 12, 12], [4], grid);
    scan([0, 12, 12, 0, 4, 8, 8, 4], [0, 0, 12, 12, 4, 4, 8, 8], [4, 4], grid);
    scan([0, 12, 12, 0, 4, 8, 8, 4, 5, 7, 7, 5], [0, 0, 12, 12, 4, 4, 8, 8, 5, 5, 7, 7], [4, 4, 4], grid);
    scan([5, 7, 7, 5, 4, 8, 8, 4, 0, 12, 12, 0], [7, 7, 5, 5, 4, 4, 8, 8, 12, 12, 0, 0], [4, 4, 4], grid);
    scan([0, 8, 0, 9, 12, 12, 9], [0, 0, 8, 9, 9, 12, 12], [3, 4], grid);
    scan([0, 8, 8, 0, 4, 12, 12, 4], [0, 0, 8, 8, 4, 4, 12, 12], [4, 4], grid);
    scan([0, 12, 12, 0, 0, 12, 12, 0], [0, 0, 12, 12, 12, 12, 0, 0], [4, 4], grid);
    scan([0, 12, 12, 0, 4, 8, 8, 8, 4, 4, 2, 2, 2], [0, 0, 12, 12, 4, 4, 4, 8, 8, 4, 2, 2, 2], [4, 6, 3], grid);
    scan([1, 11, 1, 11, 4, 8, 8, 4], [1, 11, 11, 1, 4, 4, 8, 8], [4, 4], grid);
    scan([0, 8, 0, 4, 8, 8, 4, 9, 12, 12, 9], [0, 0, 8, 4, 4, 8, 8, 9, 9, 12, 12], [3, 4, 4], grid);
    scan([-2147483648, 2147483647, 2147483647, -2147483648, 4, 8, 8, 4], [-2147483648, -2147483648, 2147483647, 2147483647, 4, 4, 8, 8], [4, 4], edges);
    scan([-2147483648, 2147483647, 2147483646, -2147483648, 2147483647, 2147483647], [-2147483648, 2147483646, 2147483645, 2147483647, -2147483648, 2147483647], [3, 3], edges);
    scan([-2147483648, 2147483647, 2147483647, -2147483648, -2147483648, 2147483647, 2147483647, -2147483648, 2147483647, 2147483646], [-2147483648, -2147483648, 2147483647, 2147483647, 2147483647, -2147483648, 2147483647, -2147483648, 2147483646, 2147483645], [4, 3, 3], edges);
}
```

在同目录运行以下 pwsh。只取用夹具中的顶点和环长度，直接用任意精度整数计算行列式和竖直射线的有向绕数，取奇偶；不调用 Wang 或复用水平射线实现。打印值须等于上面的 SHA-256。

```pwsh
function Numbers([string]$text) {
    return ,([int[]]($text -split ', '))
}
function Classify($xs, $ys, $lengths, [bigint]$x, [bigint]$y) {
    $winding = 0
    $first = 0
    foreach ($length in $lengths) {
        for ($i = 0; $i -lt $length; ++$i) {
            $a = $first + $i
            $b = $first + (($i + 1) % $length)
            $ax = [bigint]$xs[$a]; $ay = [bigint]$ys[$a]
            $bx = [bigint]$xs[$b]; $by = [bigint]$ys[$b]
            $d = ($bx - $ax) * ($y - $ay) - ($by - $ay) * ($x - $ax)
            if ($d -eq 0 -and ($x - $ax) * ($x - $bx) -le 0 -and
                ($y - $ay) * ($y - $by) -le 0) { return 2 }
            if ($ax -le $x -and $x -lt $bx -and $d -lt 0) { ++$winding }
            if ($bx -le $x -and $x -lt $ax -and $d -gt 0) { --$winding }
        }
        $first += $length
    }
    return [Math]::Abs($winding) % 2
}
$expected = [Text.StringBuilder]::new()
$bins = 0, 0, 0
foreach ($line in Get-Content -LiteralPath ./oracle.wang) {
    if ($line -notmatch '^    scan\(\[([^\]]+)\], \[([^\]]+)\], \[([^\]]+)\], (grid|edges)\);$') { continue }
    $xs = Numbers $Matches[1]
    $ys = Numbers $Matches[2]
    $lengths = Numbers $Matches[3]
    $axis = -2..14
    if ($Matches[4] -eq 'edges') {
        $axis = [int]::MinValue, -2147483647, -2, -1, 0, 1, 2, 6, 2147483645, 2147483646, [int]::MaxValue
    }
    foreach ($y in $axis) {
        foreach ($x in $axis) {
            $code = Classify $xs $ys $lengths $x $y
            ++$bins[$code]
            [void]$expected.Append($code)
        }
        [void]$expected.Append([char]10)
    }
}
if (($bins -join ',') -ne '1757,811,685') { throw 'unexpected result counts' }
$bytes = [Text.Encoding]::UTF8.GetBytes($expected.ToString())
[Convert]::ToHexString([Security.Cryptography.SHA256]::HashData($bytes))
```
