# utf8：按字节读取和校验 Unicode 标量

[Windows x64 局部验证](../openspec/changes/utf8-buffer-windows/verification.md)已通过，未完成跨平台签收。 用于文件、协议或分块输入。在将外部字节交给 `AsString()` 之前，可以先检查它们是否为 UTF-8，并给出精确的错误位置。这里数的是标量，不是屏幕宽度、字素或 UTF-16 码元。

```wang
import utf8;

fn main() {
    let data = "A茶".AsBytes();
    let item = utf8.read(data, 1);
    AssertEq(item.point, 33590);
    AssertEq(item.size, 3);
    let stream = utf8.validator();
    Assert(stream.feed(data.Slice(0, 2)));
    AssertEq(stream.completed(), 1);
    Assert(stream.feed(data.Slice(2, 4)));
    Assert(stream.finish());
    AssertEq(stream.completed(), 2);
}
```

## 数据边界

- `width(point)` 与 `encode(point)` 接收 int32。U+0000 到 U+10FFFF 中排除 U+D800–U+DFFF。非标量的宽度为 0，编码结果为空 bytes；U+0000 的编码是一个零字节。
- `read(data, offset)` 只读指定字节处的一个标量，最多看四字节。成功返回 `Scalar { point, size }`，可用 size 前进。越界、落在续字节、非法或不完整时返回 -1 和 0，不跳过、不补替换符。调用方应先判断 size，防止循环不前进。
- `valid(data)` 验证完整缓冲，`count(data)` 返回标量数，非法为 -1。`first_error(data)` 返回第一个坏序列**首字节**的零基位置，合法为 -1。空输入合法，计数 0。不跳过 BOM。不接受过长编码、孤立续字节、代理码点或越界编码。
- 流式输入每条流新建 `validator()`。按顺序调用 `feed(chunk)`；true 表示到目前为止没有错误，可能还在等后续字节。输入结束必须调用 `finish()`，多次调用结果相同，未闭合序列此时失败。首次错误保留，此后 feed 返回 false。已成功结束后 feed 也返回 false，不会更改已结束的结果。
- `completed()` 与 `error_at()` 返回 int64，分别为已完成的标量数和从流开头计算的首个坏序列位置；无错误为 -1。校验器仅保存计数和续字节条件，不保存输入引用。整段及分块均线性扫描，额外状态为常数。

## 复用已有缓冲

- `put_scalar(data, offset, point) -> int32`：从 offset 开始写一个标量，返回实际占用的 1–4 字节，窗口外不变。非标量、偏移非法或容量不足返回 0，原缓冲完整保留。写入 U+0000 成功时返回 1。
- `read_window(data, offset, length) -> Scalar`：只解码这段窗口的第一个标量。空窗、非法窗口、无效或截断的序列都返回 `point = -1, size = 0`，不会把下一字段的字节借来补齐。
- `validator().feed_window(chunk, offset, length) -> bool`：按字节数选择输入，不复制切片。打开且未失败的流接受末尾空窗；负偏移、负长度或超出缓冲的窗口返回 false，不移动流位置、不丢失未完序列，可修正参数重试。窗口内的非法 UTF-8 会让流永久失败。调用方须检查返回值，不能只看 `finish()`。错误位置只按已提交的流内字节计数，不含首尾的包头或填充。

偏移、长度与码点都使用 int32。示例 [utf8_packet.wang](../examples/utf8_packet.wang) 在两个非文本边界字节之间写入三个标量，并把最后一个标量拆成两段校验。

[实现](../crates/wang-core/stdlib/utf8.wang) · [边界与分块用例](../crates/wang-core/stdlib/tests/utf8.test.wang)。只用 Wang 及 Bytes 原语，不依赖 uri、文件、网络、反射或全局初始化。按需导入，未引用时不应进入应用模块图；宿主体积另验。生产签收按 PLAN.md 的五类平台分别验证，Wasm 不纳入。

## UTF-8 与 UTF-16 字段互转

当协议已经规定字段的字节序和长度时，使用以下四个入口。输入和输出都是 `bytes`，无需先转为字符串。

| 函数 | 输入 | 输出 |
|---|---|---|
| `to_utf16_le` | UTF-8 | UTF-16LE |
| `to_utf16_be` | UTF-8 | UTF-16BE |
| `from_utf16_le` | UTF-16LE | UTF-8 |
| `from_utf16_be` | UTF-16BE | UTF-8 |

四者都接收 `(data: bytes, offset: int32, length: int32, max_bytes: int32)`。offset、length 是原缓冲区中从零开始的偏移和长度，max_bytes 是**输出**预算，三个值的单位都是字节。可以从奇数下标开始；UTF-16 字段本身必须包含完整的双字节码元。允许在缓冲末尾指定空窗口，预算 0 即可。

```wang
import utf8;

fn main() {
    // 只取中间的 8 字节：A、茶和一个由代理对表示的茶杯。
    let packet = Crypto.HexDecodeBytes("ff410036833cd875dfff");
    let result = utf8.from_utf16_le(packet, 1, 8, 8);
    if (!result.ok) { Panic(result.code); }
    AssertEq(result.data.AsString(), "A茶🍵");
}
```

成功时返回 `Transcoded`，其中 ok 为 true、code 是空串、at 为 −1，data 为独立的输出缓冲。失败时 ok 为 false，data 为空，输入不变，不交付已转的前缀。按以下顺序检查：

1. `invalid_window`：窗口越界或偏移、长度为负。
2. `invalid_limit`：输出预算为负。
3. `invalid_utf8` 或 `invalid_utf16`：at 指向**原缓冲区中首个错误序列的起始字节**。UTF-8 沿用上面的严格规则。UTF-16 拒绝孤立低代理、未配对的高代理和残缺码元。高代理之后缺少完整低代理或配对不符，定位到高代理首字节。上例只给 6 字节时 at 为 5，即便后面还有低代理也不会跨出窗口。
4. `byte_limit`：输入合法，但完整输出超过预算。可扩大预算重试。非编码错误的 at 均为 −1。

按明确端序处理，不自动识别、添加或剥离 BOM。U+FEFF、U+FFFE、内嵌 NUL 都是数据。不会做归一化、替换坏字符或在零码元处停止。这里是完整的长度字段转换，不是零结尾字符串，也不是流式解码。

先完整校验并用 int64 计量，再分配输出、重新扫描并写入。时间 O(length)，除输出外仅用常数工作空间，不为每个标量创建结果对象；预算不限制输入扫描或总内存。调用期间必须保持输入不变。第二遍发现长度或合法性与预检矛盾时可能返回 `input_changed`，这不是并发修改检测保证。

[分帧字段示例](../examples/utf8_packet.wang) · [Windows x64 局部验证](../openspec/changes/transcode-utf16-byte-fields/verification.md)。

## 从原始字节块得到完整文本

`utf8.decoder()` 创建一条流。若上游按字节把一个字符分开，调用 `feed_window(data, offset, length, max_chunk_bytes)`，再把成功返回的 `text` 交给 [csvstream](csvstream.md) 等文本读取器。**必须先检查 ok**：空串可能是正常的空输入，也可能是还差几个字节。最后先结束解码，再结束文本读取。

```wang
import utf8;

fn main() {
    let d = utf8.decoder();
    let packet = Crypto.HexDecodeBytes("ff41f09f8db5ff");
    let a = d.feed_window(packet, 1, 4, 4);
    Assert(a.ok);
    AssertEq(a.text, "A");
    let b = d.feed_window(packet, 5, 1, 1);
    Assert(b.ok);
    AssertEq(b.text, "🍵");
    Assert(d.finish().ok);
}
```

两个方法都返回 `Decoded { ok: bool, code: string, at: int64, text: string }`。成功时 code 为空、at 为 −1；只输出完整标量，原样保留 U+0000、U+FEFF 和组合字符。比如流首 BOM 是否作为标记去掉，由 CSV 层决定。失败时 ok 为 false、text 为空，先前调用交付的文本不受影响。

| 情况 | code 与处理 |
|---|---|
| 非法窗口、负预算、新输入超过预算、累计位置超 int64 | 依次为 `invalid_window`、`invalid_limit`、`chunk_too_long`、`stream_too_long`，at 为 −1，不消费输入，可调整后重试 |
| 非法 UTF-8，或 `finish()` 时还缺续字节 | `invalid_utf8`，at 是逻辑字节流中首个坏序列的起始字节位置，从 0 开始，不含窗口外数据。该次即使有合法前缀也不交付，此后调用始终报告同一错误 |
| 验证通过而完整输出超过 int32 字节范围 | `output_too_large`，at 为 −1，可拆小本块重试 |
| 成功结束后再次输入 | `finished`，at 为 −1，即使传入空块也拒绝。再次 `finish()` 仍然成功且无文本 |

数据为 bytes，其余输入为 int32；窗口从 offset 起计 length 个字节。预算只限制本次新字节，0 仅接受合法空窗。流内最多保留 3 个未完成字节，不持有原缓冲，调用返回后可复用。完成跨块字符时，本次输出的 UTF-8 字节数最多比 length 多 3。按单一所有者使用，调用期间保持输入不变。处理时间与本块长度线性相关，可分配临时对象、切片和文本；预算不是总内存上限，不保证零分配。

只适用于**未转换**的字节，不能恢复已经逐块转成字符串时丢失的信息，也不改变 `io.read` 语义。[逐字节 CSV 联测](../crates/wang-core/stdlib/tests/utf8_stream.test.wang) · [Windows 局部验证](../openspec/changes/decode-strict-utf8-windows/verification.md)。

连续的已验证字节由 `Bytes.SnapshotUtf8Window(data, start, end)` 直接复制成独立的不可变 UTF-8 文本，不先生成一段新的 `bytes`。它沿用 Bytes 权限，接收具体 `bytes` 与有符号的半开边界，选中长度不得超过 int32 上限，可在末尾选空段。先检查窗口，再校验 UTF-8；错误位置从窗口起点计，原样保留窗口里的 BOM 和 NUL。既不产生可保存的视图，也不改变 `Decoder` 的拒绝、重试和剩余字节行为；跨块标量仍可能需要短暂的字节缓冲和拼接。
