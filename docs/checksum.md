# checksum — 分块校验与合并

按字节校验文件或消息，不要求内容是 UTF-8。三种算法都用于检测数据差错，不提供身份验证或防篡改能力。

| 一次计算 | 建立增量状态 | 空输入 | ASCII 123456789 |
|---|---|---|---|
| `crc32(data)` | `new_crc32()` | 0 | CBF43926 |
| `crc32c(data)` | `new_crc32c()` | 0 | E3069283 |
| `adler32(data)` | `new_adler32()` | 1 | 091E01DE |

右两列为十六进制。API 返回 int64，正常值在 0–4294967295。第一种是 IEEE CRC-32（反射多项式 EDB88320），第二种是 Castagnoli（82F63B78）；两者初始值及输出异或掩码均为 FFFFFFFF。Adler-32 的模数为 65521。序列化校验值前，请按协议选择 [binary](binary.md) 的大小端写入，不要把十进制文本当作四字节字段。

## 一次读取一个窗口

```wang
import checksum;

fn main() {
    let state = checksum.new_crc32c();
    let chunk = b"[123456789]";
    if (!state.write_window(chunk, 1, 9)) { Panic("bad window"); }
    AssertEq(state.sum(), 3808858755);
    state.reset();
    state.write(b"abc");
    AssertEq(state.sum(), 910901175);
}
```

- `write(data: bytes)` 追加全部原始字节。`write_window(data: bytes, offset: int32, length: int32)` 追加指定窗口，不复制整段，不持有输入。负偏移、负长度、越界返回 false，先前结果不变。允许缓冲末尾的零长度窗口。
- `sum()` 只读取当前结果，不结束写入。`reset()` 恢复初始状态，保留 CRC 表，适合连续处理短消息。每条独立数据流使用自己的状态。
- `combine(suffix: int64, length: int64)` 计算“当前前缀 + 独立后缀”的校验值，**不会把结果写回状态**。length 是后缀原始字节数，不是两段总长。分块必须按原始顺序、同一算法独立计算，接口无法自动辨别混用。负长度、超范围值、空后缀不匹配或 Adler 分量超界返回 -1。见[分块合并示例](../examples/part_checksum.wang)。

## 代价与依赖

纯 Wang [源码](../crates/wang-core/stdlib/checksum.wang)。增量写入按字节线性扫描，工作状态不随总长度增长。CRC 在创建时生成 256 个余数和小型异或表；合并通过多项式平方处理后缀长度，计算次数随长度对数增长。Adler-32 不创建 CRC 表，合并为常数次模运算。校验内部只对非负的 32 位余数做无符号除模；每轮用 16×16 表分别处理同一字节的高低四位。没有使用 CPU 专用加速指令，也没有构造 256×256 大表。

只用 Bytes、List 和语言算术，不依赖 binary、Crypto、Net、Sys 或文件权限。无全局初始化或反射根，未导入不应进入应用模块图。Foshan 上对两种 CRC 和 PNG 消费者的有限 Windows 对照见[局部证据](../openspec/changes/accelerate-checksum-windows/verification.md)。这不是跨平台、裁剪或发布验收；Wasm 为实验项。见[测试向量和切分用例](../crates/wang-core/stdlib/tests/checksum.test.wang)。
