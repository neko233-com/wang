# binary — 定宽整数、变长编码与缓冲区

`import binary;`，无需清单依赖。缓冲类型可写为 `bytes` 或 `byte[]`，反射名是 `byte[]`。所有偏移从 0 开始，单位为字节，不依赖宿主字节序或对齐。

```wang
import binary;

fn main() {
    let header = Bytes.New(4);
    binary.write_le(header, 0, 3, 66051);
    header[3] = 255;
    AssertEq(Crypto.HexEncode(header), "030201ff");
    AssertEq(binary.read_le(header, 0, 3), 66051);
    AssertEq(binary.read_signed_be(header, 3, 1), -1);
}
```

| 操作 | 无符号 | 有符号二补码 |
|---|---|---|
| 小端读取 | `read_le` | `read_signed_le` |
| 大端读取 | `read_be` | `read_signed_be` |
| 小端写入 | `write_le` | `write_signed_le` |
| 大端写入 | `write_be` | `write_signed_be` |

读取参数是 `(data: bytes, offset: int32, width: int32)`，返回 `int64`。写入在这三个参数后加 `value: int64`，直接修改原缓冲。宽度限 1–8，非法窗口或值先报错，不静默截断；无符号 8 字节读取不能超过 9223372036854775807。需要完整无符号位模式时可按有符号值读写，或直接保留原始字节。

`xor_bytes(a: bytes, b: bytes) -> bytes` 对等长输入逐字节异或，返回独立副本。不是恒定时间密码学实现。`Crypto.HexEncode(data)` 也能编码原始缓冲及其 `memview`，不要求内容是 UTF-8；只有已知为文本时才用 `.AsString()`。

## 写入现有缓冲，失败不抛错

当包头空间或整数宽度取决于输入时，可以先尝试写入，再决定是否扩容或拒绝这条记录。以下四个入口都是 `(data: bytes, offset: int32, width: int32, value) -> int32`：

| 数值类型 | 小端 | 大端 |
|---|---|---|
| int64，二补码 | `put_int_le` | `put_int_be` |
| uint64 | `put_uint_le` | `put_uint_be` |

成功返回写入的字节数，即 width（1–8）。宽度或偏移非法、缓冲剩余空间不足、数值超出指定位宽时返回 0，不截断，不修改任何字节。8 字节无符号字段支持整个 uint64 范围。每次只检查自己的字段；连续写入多个字段不会自动撤销之前成功的调用。

```wang
import binary;

fn main() {
    let packet = Bytes.New(5);
    let n = binary.put_uint_be(packet, 0, 2, 300);
    if (n == 0) { Panic("invalid id"); }
    let m = binary.put_int_le(packet, n, 3, -257);
    if (m == 0) { Panic("invalid delta"); }
    AssertEq(Crypto.HexEncode(packet), "012cfffeff");
    AssertEq(binary.put_int_be(packet, 0, 1, 128), 0);
    AssertEq(Crypto.HexEncode(packet), "012cfffeff");
}
```

## 全宽定长与复制（已写待验）

固定八字节的 `read_uint64_le(data, offset)` / `read_uint64_be(data, offset)` 返回 uint64，写入对应 `write_uint64_le(data, offset, value)` / `write_uint64_be(data, offset, value)`。例如全 FF 不再需要先读成有符号值。上面原有的 int64 入口仍拒绝超限值。

`copy(dst, dst_offset, src, src_offset, length) -> bool` 以字节为单位。窗口有负数或越界返回 false，不作部分复制。允许重叠，不需要创建临时切片。零长度可以指向缓冲尾后的位置，但不能超过它。

需要直接读写数值 `float32` 或 `float64` 时，另行 `import binary_float;`，见[定宽浮点字段](binary-float.md)。原 `binary` 只处理整数或字节，不依赖 `Math`，保留包括任意 NaN 载荷在内的全部原始位。

## 变长整数（已写待验）

每字节低七位传数据，最高位表示后续还有数据，较低的组先发。只接受最短编码，最多十字节。无符号支持整个 uint64 范围；有符号是 ZigZag 再按无符号编码，不是带符号 LEB128，也不是把负 int64 的补码直接当 uint64。

| 操作 | 无符号 uint64 | 有符号 int64 |
|---|---|---|
| 编为独立 bytes | `uvarint(value)` | `varint(value)` |
| 写入已有缓冲 | `put_uvarint(data, offset, value)` | `put_varint(data, offset, value)` |
| 读一个字段 | `read_uvarint(data, offset)` | `read_varint(data, offset)` |

```wang
import binary;

fn main() {
    let packet = Bytes.New(20);
    let n = binary.put_uvarint(packet, 0, 300);
    let m = binary.put_varint(packet, n, -150);
    AssertEq(Crypto.HexEncode(packet.Slice(0, n + m)), "ac02ab02");
    let id = binary.read_uvarint(packet, 0);
    if (!id.ok) { Panic(id.code); }
    let adjustment = binary.read_varint(packet, id.size);
    Assert(adjustment.ok);
    AssertEq(adjustment.value, -150);
}
```

写入返回字节数，空间不足或偏移非法时返回 0 且目标不变。读取结果为 UVarint 或 Varint，检查 ok 后再取 value、size。size 是相对当前 offset 消耗的字节数，成功时至少 1，不吞掉后续字段。失败时 size 和 value 为 0，code 为：

- `invalid_offset`：负偏移或超过缓冲末尾。
- `truncated`：当前没有完整字段，包括从末尾开始读；可以补充更多字节再试。
- `overflow`：第十个字节大于 1（含继续标志），超出 64 位。
- `non_canonical`：本可缩短的编码，例如 80 00。

实现只用 Wang 和 Bytes、Panic 等原语，不依赖套接字或 framing。变长操作最多处理十字节，复制线性扫描且不分配临时缓冲。分块与限额策略见 [framing](framing.md)，实用示例见[库存变动](../examples/stock_delta.wang)。解释器、归档、native 和目标平台仍待集中验收。

测试入口：`crates/wang-core/stdlib/tests/binary.test.wang`，负例见 `crates/wang-core/tests/language.rs`。
