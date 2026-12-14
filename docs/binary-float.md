# binary_float：大小端 binary64 数值字段

`import binary_float;`，不需要外部依赖。四个方法在已有 `bytes` 的指定位置读写恰好八字节，不要求对齐，不依赖宿主字节序。

| 字节序 | 读取 `(data: bytes, offset: int32) -> float64` | 写入 `(data: bytes, offset: int32, value: float64)` |
|---|---|---|
| 小端 | `read_float64_le` | `write_float64_le` |
| 大端 | `read_float64_be` | `write_float64_be` |

```wang
import binary_float;

fn main() {
    let frame = Bytes.New(10);
    frame[0] = 2;
    frame[9] = 9;
    binary_float.write_float64_be(frame, 1, -12.5);
    AssertEq(binary_float.read_float64_be(frame, 1), -12.5);
    AssertEq(frame[0], 2);
    AssertEq(frame[9], 9);
}
```

- 保留有限值（包括次正规值）、无穷和零的正负号。数值 NaN 采用正向静默 NaN，位型为 `0x7ff8000000000000`。如果协议要求原样转发任意 NaN 位型，请改用 [binary 的 uint64 方法](binary.md#全宽定长与复制已写待验)，不要读成浮点数。
- 负偏移、缓冲空间不足或超出范围都会报 `binary: invalid field`。写入先检查整个窗口，失败时不修改目标，成功时只改八个目标字节。
- `binary_float` 通过原 `binary` 的定宽字段和 `Math` 的 binary64 位转换实现。禁用 `Math` 时不可导入 `binary_float`；只导入整数 `binary` 不需要 `Math`，仍可原样读写全部 64 位。
- 已验证 Windows x64 的 VM 与默认 Cranelift PE；未对其他平台或 Wasm 作验证声明。
