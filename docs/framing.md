# framing — 按长度前缀读取二进制消息

**已写待验。** 用于一次读取只收到半条消息、或同时收到多条消息的场景。每次最多返回一条完整消息，不创建无限增长的消息队列。只处理 bytes，不做 UTF-8 转换。

```wang
import framing;

fn main() {
    let d = framing.decoder("varint", 1024);
    let chunk = Crypto.HexDecodeBytes("0200ff00");
    let a = d.next(chunk, 0);
    Assert(a.ok && a.ready);
    AssertEq(a.next, 3);
    AssertEq(Crypto.HexEncode(a.payload), "00ff");
    let b = d.next(chunk, a.next);
    Assert(b.ok && b.ready);
    AssertEq(b.payload.Len(), 0);
    AssertEq(b.next, chunk.Len());
    AssertEq(d.finish(), "");
}
```

完整示例：[用变长字段传输库存变动](../examples/stock_delta.wang)。

## 选定协议

| format | 编码调用 | 载荷为 00 FF 时的结果 |
|---|---|---|
| `le` | `frame_le(payload)` | 02 00 00 00 00 FF |
| `be` | `frame_be(payload)` | 00 00 00 02 00 FF |
| `varint` | `frame_varint(payload)` | 02 00 FF |

长度只计算载荷，前两种是四字节无符号长度，第三种使用 [binary.uvarint](binary.md)。编码产生独立缓冲，结果超出 int32 长度时 Panic。空帧合法；[server](server.md) 仅使用 le，另行限制请求不得为空。

### 写入已分配的缓冲

`put_frame_le(dst, offset, payload)`、`put_frame_be(dst, offset, payload)` 和 `put_frame_varint(dst, offset, payload)` 以相同的格式写入调用者已有的 `bytes`。偏移按字节从 0 开始；返回整个帧的字节数，从而能把多条事件依次写入同一缓冲。空载荷仍会写前缀。偏移非法或剩余空间不足返回 0，缓冲完全不变（包括头部）。不分配新的输出缓冲，也不保留载荷引用。

```wang
let packet = Bytes.New(32);
let n = framing.put_frame_le(packet, 0, b"spawn");
if (n == 0) { Panic("frame does not fit"); }
let m = framing.put_frame_le(packet, n, b"move");
if (m == 0) { Panic("frame does not fit"); }
```

## 调用约定

每条流使用一个 `framing.decoder(format, max_payload)`，上限按每帧的载荷字节数计算。上限 0 只允许空帧，负数或未知格式为配置错误，调用时 Panic。请按业务内存预算设上限。

1. 每个新块从 offset 0 开始，调用 `d.next(chunk, offset)`。
2. 先检查 **ok**。失败时不要再在当前流上重试，应报告 code 并终止。
3. **ready** 为 true 时处理 payload，长度可以是零。若 next 小于当前块长度，继续在**同一块**从 next 调用；否则等待下一块。next 是相对本块起始位置的绝对字节下标。
4. ready 为 false 且 ok 为 true，说明已耗尽本块但还需要数据。不要在相同空输入上循环调用。
5. 流结束调用 `d.finish()`。空串表示干净结束；不完整的头返回 truncated_header，头完整但载荷不全返回 truncated_payload。重复结束返回同一结果；成功结束后再提交数据得到 finished。

错误：偏移越界为 invalid_offset；变长头拒绝 overflow 和 non_canonical；超限为 too_large，**先检查再分配**。首次失败保留，之后不再消费输入；出错的步骤不交付部分消息，不影响此前已经交付的数据。不要直接修改解码器内部字段。

## 资源与裁剪

算法单次扫描，保存至多十个头字节和一条未完成载荷。仅收齐头不会分配整个载荷；首个载荷字节到达后，若还需下一块，按已验证的声明长度分配。完整载荷在一块中时直接复制切片。输入可复用，已交付的结果不会被后续读写覆盖。分块拷贝仍有逐字节执行开销，并非零拷贝视图。

[实现](../crates/wang-core/stdlib/framing.wang) 和 [回归用例](../crates/wang-core/stdlib/tests/framing.test.wang)。不需要 wang.toml 依赖、文件或网络权限；受限项目允许 framing、binary、Bytes、Panic 及调用方使用的原语即可。未导入时不应进入应用模块图。解释器、归档、native、六目标和实际裁剪待集中验收，Wasm 为实验项。
