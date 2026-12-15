# uri：订单链接、相对引用和有序表单

**已写待验。** `import uri;` 不需要外部依赖。只处理文本，不查 DNS、不连接服务器，不替换外部 `wang-url`。完整示例见 [order_link.wang](../examples/order_link.wang)。

```wang
import uri;

fn main() {
    let filters = uri.form("", 0);
    filters.add("tag", "new arrivals");
    filters.add("tag", "C++");
    let ref = uri.escape("茶/42") + "?" + filters.text();
    let link = uri.resolve("https://shop.test/v1/orders/", ref);
    if (!link.ok) { Panic(link.code); }
    Io.Println(link.text());
}
```

预期地址：`https://shop.test/v1/orders/%E8%8C%B6%2F42?tag=new+arrivals&tag=C%2B%2B`。先转义一个标识符，再拼接路径和查询分隔符；不要对整个地址调用 escape。只由点组成的标识符 `.`、`..` 仍是路径控制段，业务应单独拒绝或换成有固定前缀的标识符。

## 文本与表单

| 操作 | 约定 |
|---|---|
| `escape(text)` / `unescape(text)` | 按 UTF-8 字节编码，保留 ASCII 字母、数字和 `-._~`；空格编码为 %20，解码时 + 仍为 + |
| `form_escape(text)` / `form_unescape(text)` | 保留 ASCII 字母、数字和 `*-._`，空格与 + 互换，字面 + 编码为 %2B |
| `form(raw, max_pairs)` | 传入不含开头问号的表单或查询内容。先按 & 和第一个 = 分段再解码。忽略空段，保留空键、空值、重复键、顺序和是否带等号。非空段超过上限报 too_many_pairs，负上限报 invalid_limit |
| `Form.pairs` / `values(key)` | 前者是有序 Pair 列表，每项含 key、value、has_equals；后者返回指定键的新值列表，大小写敏感 |
| `Form.add(key, value)` / `text()` | 追加一个带等号的值，不覆盖已有项；按当前顺序重新编码，规范化转义而非保留原字节。max_pairs 只限制解析，不限制追加。失败结果不可追加，否则 Panic |

解码只执行一次，接受大小写十六进制，编码统一大写。调用方先检查 `ok`；失败时 `code` 为 bad_escape（% 后不是两个十六进制数字）、invalid_utf8（还原的字节不构成 UTF-8）或表中限额错误。失败时 Decoded.value 为空，Form.pairs 也不保留成功前缀。空字符串本身合法。编码结果超过 int32 字节范围会 Panic。

解码先在当前组件的范围内检查完整 `%HH` 并计算解码后的字节数，再创建一个恰好够用的解码缓冲；不复制中间前缀，也不发布未通过 UTF-8 检查的文本。同一组件同时含非法转义与非法 UTF-8 时先报 `bad_escape`。表单仍在解码前检查该对是否超限，先键后值，按原顺序报告首次失败。这个处理仍会保留输入快照并生成独立输出字符串，不是零拷贝接口。

## HTTP(S) 引用

- `parse(raw)` 接受绝对 HTTP(S) 地址、以 // 开头的网络路径、绝对或相对路径、仅查询、仅片段和空引用。返回 Address；先检查 ok。保留 scheme 和 host 原大小写，IPv6 主机包含方括号，port 是原始数字字符串，未指定为空。path、query、fragment 保留百分号转义，后两者不带分隔符。用 has_query、has_fragment 区分缺失和空值。`text()` 重组字段，不做二次转义或校验；无效结果返回空串。
- `resolve(base, reference)` 需要绝对基址。新引用有自己的主机时可更换来源。没有主机时沿用基址主机及端口；路径为空才沿用原路径，且此时没有问号才沿用原查询。片段不继承。合并路径后，字面点段参与消解，不能越过根，重复斜杠和编码的 %2F、%2E 保留。尾斜杠影响合并：/a/b 加 c 得 /a/c，/a/b/ 加 c 得 /a/b/c。
- 只接受已转义的 ASCII 路径、查询和片段。%HH 在此仅检查形状，解码为文本时才检查 UTF-8。主机为 ASCII 字母、数字和连字符构成的点分标签（单标签 1–63 字节，连字符不能位于两端，可有末尾根点），纯数字和点仅接受无多余前导零的四段 IPv4；方括号 IPv6 支持压缩和末尾 IPv4。不支持区标识、用户信息、IDNA 转换、其他协议或浏览器容错。
- 错误码：bad_base、unsupported_scheme、missing_authority、userinfo、bad_host、bad_port（必须为 0–65535 的十进制数字）、bad_character、bad_escape。解析通过不代表允许跳转或请求；应用需按自身规则限制来源、请求字节数及字段数量。

[Wang 实现](../crates/wang-core/stdlib/uri.wang) · [边界用例](../crates/wang-core/stdlib/tests/uri.test.wang)。只依赖 [utf8](utf8.md) 及 Bytes、List、Panic 等原语，无全局初始化副作用、反射根、文件或网络权限。输入与输出占用随文本长度增长，并非流式请求读取器。模块策略须允许传递导入 utf8；不导入 uri 不应保留其模块，实际链接体积另验。解释器、归档、native 和六目标待集中验收，Wasm 为实验项。
