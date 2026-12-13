# utf8：按字节读取和校验 Unicode 标量

**已写待验。** 用于文件、协议或分块输入。在将外部字节交给 `AsString()` 之前，可以先检查它们是否为 UTF-8，并给出精确的错误位置。这里数的是标量，不是屏幕宽度、字素或 UTF-16 码元。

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

[实现](../crates/wang-core/stdlib/utf8.wang) · [边界与分块用例](../crates/wang-core/stdlib/tests/utf8.test.wang)。只用 Wang 及 Bytes 原语，不依赖 uri、文件、网络、反射或全局初始化。按需导入，未引用时不应进入应用模块图；宿主体积另验。解释器、归档、native、C++ 和六目标待集中验收，Wasm 为实验项。
