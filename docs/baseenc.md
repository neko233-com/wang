# baseenc：字节与 ASCII 的可逆转换

**已写待验，尚未签收平台或后端。** 仓储标签、二进制主键和 URL 路径段往往不是 UTF-8 文本。`import baseenc;` 直接编码 `bytes`，解码后仍是原始字节。它不调用已有的文本接口 `Crypto.Base64Decode`，也不改变该接口对非法 UTF-8 的替换规则。编码不是加密或签名。

## 字母表与填充

| 创建方式 | 字母表（按索引排列） | 填充后的分组 |
|---|---|---|
| `baseenc.base64(padded)` | A–Z, a–z, 0–9, +, / | 每 3 字节对应 4 字符 |
| `baseenc.base64url(padded)` | A–Z, a–z, 0–9, -, _ | 每 3 字节对应 4 字符 |
| `baseenc.base32(padded)` | A–Z, 2–7 | 每 5 字节对应 8 字符 |
| `baseenc.base32hex(padded)` | 0–9, A–V | 每 5 字节对应 8 字符 |

四个函数均接收 `bool`，返回 `Codec`。传 `true` 时，最后一组不足才补 `=`，解码要求数量完全一致；传 `false` 时禁止出现 `=`。不自动换行，不忽略空白，不转换大小写，也不尝试其他字母表。空输入合法。带填充和无填充的完整组相同。

```wang
import baseenc;

fn main() {
    let url = baseenc.base64url(false);
    let shelf = url.decode_limited("-_8", 2);
    if (!shelf.ok || shelf.data.Len() != 2) { Panic("invalid shelf id"); }
    Io.Println(baseenc.base32(true).encode(shelf.data));
}
```

预期将 `FB FF` 印成 `7P7Q====`。完整业务示例 [inventory_code.wang](../examples/inventory_code.wang) 从扫描记录的一段字节生成链接和货签，不把序号转为文本。

## Codec 方法

- `encoded_len(length: int32) -> int32`：返回编码后 ASCII 字节数，含约定的填充。负长度或结果超过 2147483647 返回 -1，不分配输出。
- `encode(data: bytes) -> string`：编码全部数据；结果长度超出范围时 Panic。需要处理超长输入的程序请使用下一项。
- `encode_window(data: bytes, offset: int32, length: int32) -> Encoded`：处理从 offset 开始的 length 字节，允许末尾的空窗口。成功返回 `ok = true`、空 code 和结果 text；失败返回 `ok = false`、`invalid_window` 或 `too_large` 与空 text。
- `decode(text: string) -> Decoded`：以 int32 最大值为输出上限。
- `decode_limited(text: string, limit: int32) -> Decoded`：先把文本复制为 UTF-8 字节，再调用窗口入口。limit 是**解码后的字节上限**，不是传输长度上限；对不可信输入还应在接收时限制输入长度。
- `decode_window(data: bytes, offset: int32, length: int32, limit: int32) -> Decoded`：不复制输入窗口，不改源数据。在分配输出前检查长度、填充、上限和末位。成功时 `ok = true`、code 为空、at 为 -1、data 为独立字节缓冲；失败时 `ok = false`，data 长度为零，绝不返回部分结果。不能单靠长度判断成功。

窗口用零基字节位置。错误位置 `at` 相对于**原缓冲区**而非窗口；字符串输入按 UTF-8 字节计。缺少字符时可指向窗口之后的第一个位置。

| code | at 与含义 |
|---|---|
| `invalid_window` | -1；负偏移、负长度或窗口越界 |
| `invalid_limit` | -1；输出上限为负 |
| `invalid_character` | 不在字母表中的首个字节 |
| `invalid_length` | 第一个填充字节或窗口末尾；有效字符数无法对应整数个字节 |
| `invalid_padding` | 首个不允许或多出的 `=`、填充后的非法字节，或缺少填充时的窗口末尾 |
| `limit_exceeded` | -1；完整输出超过上限 |
| `non_canonical` | 最后一个有效字符；未用的低位不为零，如 `Zh==` 不是 `Zg==` 的合法替代 |

## 增量编码

- `codec.encoder(max_input_bytes, max_wire_bytes)` 创建顺序、单消费者编码器。输入上限以被接受的原始字节计；输出上限包含最终 ASCII 和约定填充。负上限拒绝为 `invalid_limit`。
- `push(data, offset, length)` 可用不同缓冲区或同一缓冲区的多个窗口。它只返回本次形成的完整组，未满的尾部由编码器以整数保留；不会保留或改写输入缓冲区。调用方按顺序拼接各次结果。
- 同次调用先检查窗口和累计预算，再读取源字节或分配输出，即使超预算的部分只会在 `finish()` 输出。坏窗口可重试；`input_limit_exceeded` 与 `wire_limit_exceeded` 为粘滞错误，不返回错误调用的部分结果、不推进计数，已返回的较早完整组不撤销。
- `finish()` 最多一次返回带正确位填充及约定 `=` 的最后一组；其后重复完成返回空文本，继续 `push` 报 `finished`。`input_count()` 统计接受的输入字节，`output_count()` 只统计已交付的 ASCII 字节，含最终填充。
- [扫描记录示例](../examples/inventory_code.wang) 逐段喂入两个原始字节，仍输出 `-_8` 和 `7P7Q====`，不读取记录的版本／状态字节。新入口及窗口复用用例保留到统一 Windows 回归，尚未运行。

## 依赖、裁剪与验收

- [源码](../crates/wang-core/stdlib/baseenc.wang) 全部为 Wang；使用 `Bytes`、整数运算及整块编码的 `Panic`，无其他包、文件、网络、动态库、全局初始化或反射根。模块策略必须允许原始包名，不因别名绕过授权。未导入时不加载此模块；单独导入的归档仅需 baseenc。二进制裁剪与实际体积另行验收。
- 时间复杂度与输入长度成正比。单组编码和流式解码最多持有 40 位累积值；长度计算用 int64 再检查 int32。解码使用固定 256 字节反查表；单窗口解码不复制原窗口，流式解码会在预算内取得当次窗口快照。流式编码不保留输入窗口。任何入口均不支持 MIME 宽松解码。
- [Wang 用例](../crates/wang-core/stdlib/tests/baseenc.test.wang) 覆盖已知向量、全部字节、空值、非法拼写、长度上界及窗口；[策略用例](../crates/wang-core/tests/stdlib_policy.rs) 覆盖拒绝、别名和归档。集中验收时对照解释器、Cranelift 及归档，Windows/MSVC、Linux 静态 musl 和 macOS/Darwin 依主线矩阵核验；Wasm 为实验目标。

## 十六进制字节窗口（Base16，已写待验）

`hex_encode_window(data, offset, length, limit)` 返回小写 ASCII 的 `Encoded`，`hex_decode_window(data, offset, length, limit)` 返回独立的 `Decoded` 字节。两个入口只用 Wang 处理字节，参数依次为 `bytes` 和三个 `int32`，上限按**输出字节数**计算。末尾空窗口合法。解码接受大小写混合，不去除空白，不接受前缀、分隔符或填充。与 Base32hex 无关。

先检查窗口和非负上限；解码再按奇数长度（`invalid_length`，位置为窗口末尾）、超限（`limit_exceeded`）、非法字符（`invalid_character`，首个错误的绝对字节位置）的顺序拒绝。编码先比较长度和上限的一半，超限不分配结果。失败不返回部分输出。

```wang
import baseenc;

fn main() {
    let packet = b"!00aBFf?";
    let field = baseenc.hex_decode_window(packet, 1, 6, 3);
    if (!field.ok) { Panic(field.code); }
    let label = baseenc.hex_encode_window(field.data, 0, field.data.Len(), 6);
    if (!label.ok) { Panic(label.code); }
    Io.Println(label.text); // 00abff
}
```

集中验收用例：`crates/wang-core/stdlib/tests/baseenc.test.wang` 中的 `hex_window_octets` 和 `hex_window_refusals`。
