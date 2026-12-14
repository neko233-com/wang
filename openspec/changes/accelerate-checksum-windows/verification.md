# Windows 局部验收：CRC 增量窗口

Foshan，基准 `77dd68a68fd691538a51a89251f7ee6454a53b62`。只验当前 Windows x64，不是全仓、其他平台或稳定发布门禁。

## 重建与行为

- 编译器 SHA-256 `7223E8144B7E0A806BC70CA8F6ED964D09CA615622FF7CE48DA846C935CFD616`；源码 `checksum.wang` 的 SHA-256 `A9A1676ACCC063C7D783C643D3CE07376669BD1AC579ED1C171AB291F85CED3C`。核对编译器逐字节包含源码、四个已有 Windows COFF 对象。单次离线构建成功，既有 Rust 警告未改。
- 两端各通过 checksum 6/6（新增 2）、png 6/6，两个既有示例测试分别 1/1。两个测试文件 `wang-check/1` 均无诊断，原生未跳过或回退。新旧源码 VM、新归档和真实 x64 PE 的 stdout 逐字节相同。
- `part_checksum` 输出 `3808858755` 和 LF；`atlas_png` 输出原 86 字节 PNG 的小写十六进制和 LF，stdout SHA-256 `0501BF62075EFD480FF8B57A9FD0C1C8A25D45691B8F627A4E2109C1E645501A`。
- 所有自有命令用隐藏进程句柄、启动时间和截止时间管理（构建 420 秒、单项至多 65 秒），通过后核对 71 份受控子进程退出日志，无同一 PID 且启动时间相同的残留。没有按名称终止进程。

局部复现（pwsh 7，已有本机运行时对象和依赖缓存，命令置于上述进程期限内）：

```powershell
$env:CARGO_PROFILE_DEV_DEBUG='0'
$env:CARGO_INCREMENTAL='0'
cargo build --locked --offline -p wang-cli --bin wang -j 2
$w = '.\target\debug\wang.exe'
foreach ($file in 'checksum','png') {
    $case = "crates/wang-core/stdlib/tests/$file.test.wang"
    & $w check $case --json
    & $w test $case --strict -j 1
    & $w test $case --strict --native -j 1
}
foreach ($test in 'test_message_crc32c','test_png_atlas_export') {
    & $w test examples/tests.test.wang $test --strict -j 1
    & $w test examples/tests.test.wang $test --strict --native -j 1
}
foreach ($name in 'part_checksum','atlas_png') {
    & $w run "examples/$name.wang"
    & $w build-lib "examples/$name.wang" -o "target/$name.wanglib"
    & $w run "target/$name.wanglib"
    & $w build "examples/$name.wang" --no-plugins -o target/consumer
    & "target/consumer/$name.exe"
}
openspec validate accelerate-checksum-windows --strict
openspec validate stdlib-checksum --type spec --strict
```

## 取舍与对照

A/B 用同一个已保留的旧 CLI（SHA-256 `BA67EEE9DB02A8F738FD722E0B9D761714BC36E4C47E8057D02204E60B1B5901`），不是换编译器前后比。核对其嵌入的 checksum、png、binary 与基准源码相同。在各自隔离目录放下方 `bench.wang`、对应的旧/新 `checksum.wang`、将 `import checksum;` 改为 `import "checksum.wang" as checksum;` 的同一份 `png.wang`。实际交付源码与计时版本只差三行注释。使用 `wang build bench.wang --no-plugins -o out`，核对 MZ、PE 签名与机器码 0x8664，设置 `WANG_AOT_MEMSTATS=1` 运行产物。每个进程先暖身一轮，再记 8 轮合计；计时不含启动、数据构造或打印。CRC 复用实例累计输入；PNG 每次完整编码并读取 IDAT CRC。时间为 `Time.NowUs()` 差值，非 CPU 周期；配对交替先后，前后均未见 Cargo/rustc。仅用于此次取舍，不设机器相关的性能门槛。

| 先后 | IEEE 旧/新 μs | Castagnoli 旧/新 μs | PNG 旧/新 μs |
| --- | ---: | ---: | ---: |
| 旧新 | 51197 / 29684 | 50036 / 30071 | 58346 / 38221 |
| 新旧 | 51093 / 29497 | 50871 / 31026 | 58823 / 39491 |
| 旧新 | 52502 / 30578 | 51157 / 31531 | 61829 / 39487 |
| 新旧 | 51599 / 34966 | 53436 / 31627 | 62705 / 38030 |
| 旧新 | 52573 / 32383 | 52535 / 30178 | 61958 / 40438 |
| 新旧 | 51446 / 31444 | 51713 / 32030 | 60817 / 38223 |
| 中位数 | 51522.5 / 31011 | 51435 / 31278.5 | 61323 / 38855 |

- 该探针 PE 文件 26624 → 26112 字节；首节 `.text` 虚拟大小 20560 → 20480，文件占用 20992 → 20480。两个版本 12 个进程的分配统计均为 `alloc_n=386 alloc_bytes=731160 free_n=80 free_bytes=4608 cur_bytes=726552 peak_bytes=727536`。这是整个探针进程的数据，不是单函数零分配或无泄漏证明。
- VM 另用 16×16、stride 64、上限 1200、1024 字节，同样一次暖身，记两次合计，4 对交替。中位数依次为 218109 → 190814.5、220124 → 184561、309273 → 266831 μs。两端任务量不同，不做 VM 对原生比值。
- 每次 PE 测量的末三值都是 1875654999、1097667925、13779430984；VM 小样本为 1714224064、499706050、2461104084。下方独立参考复核两组值。未从这里推算其他数据分布、机器或项目速度。

```wang
import "checksum.wang" as checksum;
import "png.wang" as png;
import binary;

fn trial(data: bytes, n: int32) {
    let c = checksum.new_crc32();
    let d = checksum.new_crc32c();
    let start = Time.NowUs();
    for i in 0..n {
        c.write(data);
    }
    let first = Time.NowUs();
    for i in 0..n {
        d.write(data);
    }
    let second = Time.NowUs();
    var total: int64 = 0;
    for i in 0..n {
        let frame = png.encode_rgba8(data, 0, 128, 128, 512, 66000);
        Assert(frame.ok);
        total += binary.read_be(frame.data, frame.data.Len() - 16, 4);
    }
    let last = Time.NowUs();
    let a = first - start;
    let b = second - first;
    let p = last - second;
    let x = c.sum();
    let y = d.sum();
    Io.Println("{a} {b} {p} {x} {y} {total}");
}

fn main() {
    let data = Bytes.New(65536);
    for i in 0..65536 {
        data[i] = (i * 197 + (i / 251) * 97 + (i / 463) * 31 + 23) % 256;
    }
    trial(data, 1);
    trial(data, 8);
}
```

## 独立参考

以下一次性探针用当前 CLI 分别 `run` 和 `build --no-plugins` 后运行 x64 PE。两者 stdout 完全一致，SHA-256 `CE85C35C7A02AC4553BEC7C9235215031E5013AD600059B6D3D781DB03C5C6C3`。将原始 stdout、atlas_png 示例 stdout 分别保存为同目录 `oracle.txt`、`atlas_png.txt`。用 `python -I reference.py` 复核 12 个固定值（含最大后缀长度）、64 个窗口和、2 张逐字节完整 PNG 和 2 组计时探针结果。Python 只用作独立金标，不是包依赖。

```wang
import checksum;
import png;

fn main() {
    let data = Bytes.New(1024);
    for i in 0..1024 {
        data[i] = (i * 197 + (i / 251) * 97 + (i / 463) * 31 + 23) % 256;
    }
    let ieee = checksum.new_crc32();
    let cast = checksum.new_crc32c();
    for i in 0..32 {
        ieee.reset();
        cast.reset();
        let offset = (i * 113) % 739;
        let len = (i * 131) % 283;
        let cut = (i * 41) % (len + 1);
        Assert(ieee.write_window(data, offset, cut));
        Assert(cast.write_window(data, offset, cut));
        Assert(ieee.write_window(data, offset + cut, len - cut));
        Assert(cast.write_window(data, offset + cut, len - cut));
        Io.Println(ieee.sum());
        Io.Println(cast.sum());
    }
    let out = png.encode_rgba8(data, 0, 16, 16, 64, 1200);
    Assert(out.ok);
    Io.Println(Crypto.HexEncode(out.data));
}
```

```python
import hashlib, struct, zlib
from pathlib import Path

root = Path(__file__).parent

def shift(v, poly):
    for _ in range(8):
        v = (v >> 1) ^ (poly if v & 1 else 0)
    return v

def castagnoli(data):
    state = 0xffffffff
    for b in data:
        state = shift(state ^ b, 0x82f63b78)
    return state ^ 0xffffffff

def advance(raw, count, poly):
    # Linear transition for one zero octet, then repeated matrix squaring.
    cols = [shift(1 << i, poly) for i in range(32)]
    def apply(word):
        value = 0
        for i in range(32):
            if word & (1 << i): value ^= cols[i]
        return value
    while count:
        if count & 1: raw = apply(raw)
        cols = [apply(col) for col in cols]
        count >>= 1
    return raw

for digest, poly, expected in [
    (zlib.crc32, 0xedb88320, (3737420202,1462566279,688229491,3661340938,16331846,4247976373)),
    (castagnoli, 0x82f63b78, (1815198988,759087493,2621708363,728818567,1383945041,2316542414))]:
    data = bytes(range(256))
    got = tuple(map(digest, (data[:127], data[127:], data, data[::-1])))
    for sample in [b"", data]:
        raw = digest(sample) ^ 0xffffffff
        assert advance(raw, 127, poly) ^ 0xffffffff == digest(sample + bytes(127))
        got += (advance(raw, 2**63-1, poly) ^ 0xffffffff,)
    assert got == expected, got

def payload(n):
    return bytes((i*197 + i//251*97 + i//463*31 + 23) % 256 for i in range(n))

def png(data, side):
    def chunk(tag, value):
        return struct.pack(">I", len(value)) + tag + value + struct.pack(">I", zlib.crc32(tag + value))
    rows = b"".join(b"\0" + data[i:i+4*side] for i in range(0, len(data), 4*side))
    stream = b"\x78\x01"
    for start in range(0, len(rows), 4096):
        block = rows[start:start+4096]
        stream += struct.pack("<BHH", start+len(block) == len(rows), len(block), 65535-len(block)) + block
    stream += struct.pack(">I", zlib.adler32(rows))
    assert zlib.decompress(stream) == rows
    return (b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR",struct.pack(">IIBBBBB",side,side,8,6,0,0,0))
            + chunk(b"IDAT",stream) + chunk(b"IEND",b""))

obs = (root/"oracle.txt").read_text().splitlines()
assert len(obs) == 65
data = payload(1024)
for i in range(32):
    off, size = i * 113 % 739, i * 131 % 283
    window = data[off:off+size]
    assert (int(obs[2*i]),int(obs[2*i+1])) == (zlib.crc32(window),castagnoli(window))
assert bytes.fromhex(obs[-1]) == png(data, 16)
tile = bytes.fromhex("ff0000ff00ff00ff0000ff80ffffffff")
assert bytes.fromhex((root/"atlas_png.txt").read_text()) == png(tile,2)
for n, side, exp in [(8,128,(1875654999,1097667925,13779430984)),(2,16,(1714224064,499706050,2461104084))]:
    data = payload(side*side*4)
    out = png(data, side)
    crc = struct.unpack_from(">I",out,len(out)-16)[0]
    assert (zlib.crc32(data*n),castagnoli(data*n),crc*n) == exp
print("oracle: 12 field values, 64 window sums, 2 complete PNGs, 2 benchmark triples")
print("oracle sha256",hashlib.sha256((root/"oracle.txt").read_bytes()).hexdigest())
```
