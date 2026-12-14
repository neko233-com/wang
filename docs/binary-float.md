# binary_float：大小端 binary32 / binary64 数值字段

`import binary_float;`，不需要外部依赖。在现有 `bytes` 的 `offset: int32` 处读写四或八字节，不要求对齐，不依赖宿主字节序。写入的值和读取结果使用对应的 `float32` 或 `float64` 类型。

| 类型 | 字节序 | 读取 | 写入 |
|---|---|---|---|
| `float32`，4 字节 | 小端 | `read_float32_le` | `write_float32_le` |
| `float32`，4 字节 | 大端 | `read_float32_be` | `write_float32_be` |
| `float64`，8 字节 | 小端 | `read_float64_le` | `write_float64_le` |
| `float64`，8 字节 | 大端 | `read_float64_be` | `write_float64_be` |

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

- 保留有限值（包括次正规值）、正负无穷和零的正负号。数值 NaN 采用正向静默 NaN：binary32 为 `0x7fc00000`，binary64 为 `0x7ff8000000000000`。若要原样转发任意 NaN 位型，用 [binary](binary.md) 的四字节整数读写或全宽 uint64 入口，不要转成浮点。
- 负偏移、缓冲空间不足或超出范围都会报 `binary: invalid field`。写入先检查整个窗口，失败时不修改目标，成功时只改四或八个目标字节。
- `binary_float` 以原 `binary` 的定宽字段和 `Math` 的对应宽度位转换实现，不经 float64 转换 binary32。禁用 `Math` 时不可导入 `binary_float`；只导入整数 `binary` 不需要 `Math`。
- 已验证 Windows x64 的源码 VM、源码归档和默认 Cranelift PE；未对其他平台或 Wasm 作验证声明。
