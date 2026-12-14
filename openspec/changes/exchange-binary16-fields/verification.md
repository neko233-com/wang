# Foshan Windows x64：binary16 交换字段

在 `51b1d951544e8064cc4ac1f55f02ee30e4b714ce` 的独立工作树中，只做本次改动的局部组。无语言、包注册、依赖、运行时或 ABI 改动。未执行整库、跨平台、引擎或发布门禁。

- 编译前用上一版 CLI 对 binary_float.wang、binary_float.test.wang、half_vertices.wang 和 examples/tests.test.wang 逐一 `wang format <file> --check`。本地专用缓存执行一次 `cargo build --locked --offline -p wang-cli --bin wang -j 2`，dev 无调试信息、关闭增量。原有编译警告未在此处处理。临时快照 SHA-256 `9112A555B38CAF9AEFFEB4CBFFDF762B9C91BF8F2531DC277787B8B1B7E2E6F5`。逐字节核对包含新的 binary_float.wang 和四个 Windows 运行时对象，保留原快照。
- 对库测试文件和示例执行 `wang check <file> --json`：均返回 wang-check/1、ok、三个模块、无诊断。
- `wang test crates/wang-core/stdlib/tests/binary_float.test.wang --strict -j 1` 及增加 `--native` 的版本各通过 8/8（新增 5 项），包括符号零、次正规值、舍入进位和窗口拒绝、哨兵不变、重试。read/write 的非法窗口诊断复用原 binary 入口，按调用链复核；本组实际执行的失败用例覆盖 put 的拒绝，并未单独触发 Panic。
- `wang test examples/tests.test.wang test_binary_float_ --strict -j 1` 及增加 `--native` 的版本均通过 2/2：旧遥测包和新 UV 对。
- `wang run examples/half_vertices.wang`、`wang build-lib examples/half_vertices.wang -o target/binary16-evidence/half_vertices.wanglib` 后运行归档、`wang build examples/half_vertices.wang --no-plugins -o target/binary16-evidence/pe` 后运行 half_vertices.exe。三者均输出 `020030003a0039003c` 和一个 LF，共 19 字节。验证示例和下述参考程序的 MZ、PE 签名、AMD64 机器类型。
- 22 个自有进程均已等待退出，逐个核对 PID、启动时间和退出码，无残留。Cargo 期限 420 秒，库测试 65 秒，逐位对照 VM 140 秒，其他 CLI / PE / Python 40 秒。严格验证范围为 `exchange-binary16-fields` 和 `stdlib-bytes`。

## 一批独立字节对照

按 0..65535 位型升序，每项输出四字节大端 binary32 和两字节大端 binary16 回写值。另取所有 31 个有限指数下六个区间、正负两个符号的半程值和上下两个相邻 binary32 值，共 1,116 项。最大有限值以上的舍入阈值以 65536 作为下一数学格点。Python 标准库 [struct](https://docs.python.org/3/library/struct.html#format-characters) 独立计算各值；显式应用 Wang 的 NaN 策略和溢出转无穷策略。不是两个后端只互相比较，也不是穷举 binary32 输入。

保存以下代码为 `target/binary16-evidence/reference.py`，从仓库根目录运行 `python -I target/binary16-evidence/reference.py make`。用 `wang run target/binary16-evidence/oracle.wang` 和 `wang build target/binary16-evidence/oracle.wang --no-plugins -o target/binary16-evidence/oracle-pe` 后的 oracle.exe 分别取标准输出，两份均为 790,897 字节且相同。把其中一份保存成同目录 oracle.hex 后运行 `python -I target/binary16-evidence/reference.py check`，逐字节比较通过。解码后 395,448 字节，SHA-256 `b83cc4f40009b8bf7becfc96caadb4578a74d369b1f049b36135aa4d0d5a98b6`。

```python
from pathlib import Path
import hashlib, math, struct, sys

root = Path(__file__).parent
def half(word):
    return struct.unpack(">e", word.to_bytes(2,"big"))[0]

def encode(x):
    if math.isnan(x):
        return b"\x7e\x00"  # Wang numeric NaN policy
    try:
        return struct.pack(">e", x)
    except OverflowError:
        return struct.pack(">e", math.copysign(math.inf,x))

expected = bytearray()
for word in range(65536):
    x = half(word)
    expected.extend(b"\x7f\xc0\x00\x00" if math.isnan(x) else struct.pack(">f",x))
    expected.extend(encode(x))

values = bytearray()
for exp in range(31):
    for low in (0,1,2,511,1022,1023):
        k = exp*1024 + low
        next_value = 65536.0 if k == 0x7bff else half(k+1)
        middle = (half(k)+next_value)/2
        m = int.from_bytes(struct.pack(">f",middle),"big")
        for sign in (0,0x80000000):
            for delta in (-1,0,1):
                raw = (sign + m + delta).to_bytes(4,"big")
                values.extend(raw)
                expected.extend(encode(struct.unpack(">f",raw)[0]))

if sys.argv[1] == "make":
    (root/"oracle.wang").write_text("""import binary_float;

fn main() {
    let src = Bytes.New(2);
    let values = Crypto.HexDecodeBytes("%s");
    let dst = Bytes.New(393216 + values.Len() / 2);
    var i: int32 = 0;
    while (i < 65536) {
        src[0] = i / 256;
        src[1] = i %% 256;
        let x = binary_float.read_float16_be(src, 0);
        binary_float.write_float32_be(dst, i * 6, x);
        binary_float.write_float16_be(dst, i * 6 + 4, x);
        i += 1;
    }
    var pos: int32 = 0;
    while (pos < values.Len()) {
        let y = binary_float.read_float32_be(values, pos);
        binary_float.write_float16_be(dst, 393216 + pos / 2, y);
        pos += 4;
    }
    Io.Println(Crypto.HexEncode(dst));
}
""" % values.hex(),encoding="ascii")
elif sys.argv[1] == "check":
    got = bytes.fromhex((root/"oracle.hex").read_text())
    if len(got) != len(expected):
        raise ValueError((len(got),len(expected)))
    for i, (a,b) in enumerate(zip(got,expected)):
        if a != b:
            raise ValueError(f"byte {i}: got {a:02x}, expected {b:02x}")
else:
    raise ValueError("make or check")
print(sys.argv[1], "65536 words",len(values)//4,"rounding inputs",len(expected),"bytes", hashlib.sha256(expected).hexdigest())
```
