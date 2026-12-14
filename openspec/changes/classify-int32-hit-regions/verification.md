# Foshan Windows x64：整数地图点选

基线 `1c86dcc2160c3a22b43a89ae2eef7778c6915630`。只验 hit2d、包登记及本次消费组；不是整仓、跨平台、引擎或发布签收。

- 先用上一版 CLI 核对四个 Wang 文件的 `format --check`，并将示例和测试临时改成相对路径导入该源码通过检查。以已核对的本机运行时对象、独立缓存、dev 无调试信息、关闭增量执行 `cargo build --locked --offline -p wang-cli --bin wang -j 2`。CLI SHA-256 `C8F137DB90730F9CFA2DB10117D67CA03ADD6E83D99E3CCCD028058A6E91F589`，逐字节核对内含 hit2d.wang 和四个运行时对象。原有编译警告未在此处处理。
- `cargo test --locked --offline -p wang-core --lib -j 2 builtin_packages::tests -- --test-threads=1` 通过 2/2。内置 26→27，仅增加源码登记。
- `wang check <file> --json` 对库测试和地图示例都返回 wang-check/1、ok、4 个模块、无诊断。执行 `wang test crates/wang-core/stdlib/tests/hit2d.test.wang --strict -j 1`、`wang test examples/tests.test.wang test_hit2d_triangle_selection --strict -j 1` 及增加 `--native` 的版本，分别为 VM、PE 各 7/7 和 1/1。覆盖极端差值、乘积只差一、共线重叠、零长度边、凹角、窗口外哨兵、非法形状和预算重试。
- `wang run examples/select_region.wang`、`wang build-lib examples/select_region.wang -o target/hit2d-evidence/select_region.wanglib` 后运行归档、`wang build examples/select_region.wang --no-plugins -o target/hit2d-evidence/pe` 后运行 select_region.exe。地面、墙和凹区缺口分别输出 1、2、0，LF 结尾，6 字节完全一致。归档 SHA-256 `3F57ADEA440BD790856AE9961C9278EC071BAC25852DE1BFD35BB0B42DFCFED8`；PE SHA-256 `476F8C876F7008508498EDCF2BE20635C65C8DFDB2C9EE643BF36699B155C514`。核对全部独立 PE 的 MZ/PE/AMD64 标识。
- 所有自有命令均按句柄等待退出，Cargo 各 420 秒期限、库测试与独立参考 VM 各 65 秒，其余 CLI、PE 和 Python 各 40 秒；29 个进程退出码均为 0，复核 PID 和启动时间，无残留。OpenSpec 严格验证仅限 classify-int32-hit-regions 和 stdlib-hit2d。

## 分配计数

下方 COUNT 分别替换为 3 和 4096，以 `wang build <file> --no-plugins -o <dir>` 构建，两者均先构造相同的 4096 行表，交替端点 (0,0)、(2,2)，查询点在右侧，遍历整个选定窗口。仅运行 PE 时设 `WANG_AOT_MEMSTATS=1`。两个完整程序的 Wang arena 均为 alloc_n=4、alloc_bytes=32976。另一个独立的地图示例（含表构造、3 次点选和打印）为 10 次、656 字节。此处只验证上述输入未见分配计数随选取长度增加；不承诺零分配、所有路径或宿主内存用量。

```wang
import hit2d;
import soa;

fn main() -> int32 {
    let t = soa.int32_table(4096, 2);
    var i: int32 = 0;
    while (i < 4096) {
        t.set(0, i, (i % 2) * 2);
        t.set(1, i, (i % 2) * 2);
        i += 1;
    }
    let p = hit2d.point(3, 1);
    if (hit2d.locate(t, 0, 1, 0, COUNT, 4096, p) != 0) { return 19; }
    return 0;
}
```

## 独立几何参考

把下列两段保存为同目录 template.txt 和 reference.py。运行 `python -I reference.py make`，分别 `wang run oracle.wang` 和 `wang build oracle.wang --no-plugins -o oracle-pe` 后运行 oracle.exe。标准输出逐字节一致，保留原始 LF 无 BOM 为同目录 oracle.txt，执行 `python -I reference.py check`。方向用任意精度整数直接取叉积；线段用有理参数解两直线，平行时看共线点投影；点选用分数交点横坐标。共 256 个方向、256 个闭线段判定、32 组各 9 个查询的正反两个绕序，合计 1088 项，2271 字节 SHA-256 `335ae7192cf2aa05d8ff3b5665077a0756711a8541bb44c5abb25c24166ce950`。

```wang
import hit2d;
import soa;

fn pt(t: soa.Int32Table, i: int32) -> hit2d.Point {
    return hit2d.point(t.get(0, i), t.get(1, i));
}

fn main() {
    let data = Crypto.HexDecodeBytes("HEX_DATA");
    let t = soa.wrap_int32(soa.int32_layout(2048, 2), data);
    var i: int32 = 0;
    while (i < 1024) {
        let a = pt(t, i);
        let b = pt(t, i + 1);
        let c = pt(t, i + 2);
        let d = pt(t, i + 3);
        Io.Println(hit2d.orientation(a, b, c));
        if (hit2d.segments_intersect(a, b, c, d)) {
            Io.Println(1);
        } else {
            Io.Println(0);
        }
        i += 4;
    }
    while (i < 2048) {
        var k: int32 = 7;
        while (k < 16) {
            let p = pt(t, i + k);
            Io.Println(hit2d.locate(t, 0, 1, i, 7, 7, p));
            k += 1;
        }
        i += 16;
    }
}
```

```python
from pathlib import Path
from fractions import Fraction
import hashlib, random, struct, sys

root = Path(__file__).parent
rng = random.Random(233)
lo,hi = -(2**31),2**31-1
edge = [lo,lo+1,-2,-1,0,1,2,hi-1,hi]
def sample():
    if rng.randrange(2):
        return (rng.choice(edge),rng.choice(edge))
    return (rng.randint(lo,hi),rng.randint(lo,hi))

def sub(a,b):
    return (a[0]-b[0],a[1]-b[1])
def cross(a,b):
    return a[0]*b[1]-a[1]*b[0]
def orient(a,b,p):
    d = cross(sub(b,a),sub(p,a))
    return int(d>0)-int(d<0)
def on(a,b,p):
    return (orient(a,b,p)==0 and
            sum(x*y for x,y in zip(sub(p,a),sub(p,b)))<=0)
def intersects(a,b,c,d):
    r,s,q = sub(b,a),sub(d,c),sub(c,a)
    det = cross(r,s)
    if not det:
        return on(a,b,c) or on(a,b,d) or on(c,d,a) or on(c,d,b)
    return 0<=Fraction(cross(q,s),det)<=1 and 0<=Fraction(cross(q,r),det)<=1
def locate(poly,p):
    hits = 0
    for a,b in zip(poly,poly[1:]+poly[:1]):
        if on(a,b,p):
            return 2
        if min(a[1],b[1])<=p[1]<max(a[1],b[1]):
            t = Fraction(p[1]-a[1],b[1]-a[1])
            hits += a[0]+t*(b[0]-a[0]) > p[0]
    return hits%2

coords, values = [],[]
for i in range(256):
    a,b,c,d = (sample() for _ in range(4))
    if i%8 == 0: c = a
    if i%8 == 1: b = a
    if i%8 == 2: d = c
    coords.extend([a,b,c,d])
    values.extend([orient(a,b,c),int(intersects(a,b,c,d))])

for i in range(32):
    poly = [sample() for _ in range(7)]
    if i%2: poly[5] = poly[4]
    if i%3==0: poly[2] = (poly[2][0],poly[3][1])
    queries = [poly[0],poly[4],(0,0),(lo,hi)] + [sample() for _ in range(5)]
    for shape in (poly,poly[::-1]):
        coords.extend(shape+queries)
        values.extend(locate(shape,p) for p in queries)
assert len(coords)==2048 and len(values)==1088
if sys.argv[1]=="make":
    data = b"".join(struct.pack("<i",v) for col in zip(*coords) for v in col)
    src = (root/"template.txt").read_text().replace("HEX_DATA",data.hex())
    (root/"oracle.wang").write_text(src,encoding="ascii")
elif sys.argv[1]=="check":
    expected = "".join(f"{v}\n" for v in values).encode("ascii")
    got = (root/"oracle.txt").read_bytes()
    if got != expected: raise ValueError("unexpected predicates")
    print(len(values),len(got),hashlib.sha256(got).hexdigest())
else:
    raise ValueError("make or check")
```
