# csvstream：分块读取 CSV 与分隔文本

**已写待验。** `import csvstream;` 直接使用，不需要工程依赖。适合把文本拆成字符串行，保留编号、前导零和金额精度。包不读取文件，不解释表头，不猜测列类型。与外部 `wang-csv` 的整段对象映射接口独立，不替换或重定向已有依赖。

## 一次解析

```wang
import csvstream;

fn main() {
    let text = csvstream.encode_row(["0001", "A,B", "19.99"], ",");
    let result = csvstream.parse(text, ",", 3, 256, 10);
    if (!result.ok) {
        Io.Println(result.code);
        return;
    }
    Io.Println(result.rows.Get(0).fields.Get(1)); // A,B
}
```

`parse(text, delimiter, max_columns, max_chars, max_records)` 失败时整个结果没有行。每条 `Row.fields` 是独立的 `List<string>`。只限制最多列数，不补齐短行；固定列宽由业务验证。

`encode_row(fields, delimiter)` 接受只读字符串列表或数组，每列加双引号，内部双引号写成两个，引号内换行不变，行尾写 CRLF。一个空字符串编码为 `""` 加 CRLF。它不会修改以等号等开头的内容，不提供电子表格公式防护。

`encode_rows(rows: ReadOnlyList<Row>, delimiter)` 直接接受 `parse(...).rows` 或其他只读行序列，顺序拼接相同的逐行编码。例：`let output = csvstream.encode_rows(result.rows, ",");`。空表输出空字符串；一个空字段的行仍输出 `""` 加 CRLF，零字段行仍失败。两种写法都要求有效分隔符，不修改输入字段或自动补齐短行。整表写出会累积输出文本；大表可循环用 `encode_row`，由调用方写往目标。

## 分块输入

```wang
import csvstream;

fn main() {
    let d = csvstream.reader(",", 5, 4096, 10000);
    let first = d.feed("id,note\r\n0001,\"two");
    if (!first.ok) { Io.Println(first.code); return; }
    Io.Println(first.rows.Get(0).fields.Join("|"));
    let second = d.feed("\nlines\"");
    if (!second.ok) { Io.Println(second.code); return; }
    let tail = d.finish();
    if (!tail.ok) { Io.Println(tail.code); return; }
    Io.Println(tail.rows.Get(0).fields.Get(1));
}
```

每次 `feed` 只返回本次完成的行。最后必须调用 `finish()`，提交没有行尾的末行并检查未配对引号。结束成功后每次重复调用 `finish()` 都返回成功空批；再调用 `feed`（即使是空块）只拒绝本次调用并报告 `finished`，不会改变成功结束的状态。**分块失败时同一批也可能包含出错前已完整的行**，已交付的行不撤回。需要全有或全无时使用 `parse`，或在最后一次成功前不提交业务事务。

- 每块必须已经解码为 Wang 字符串；不能将一个 UTF-8 标量的字节分别解码。首个非空块开头只去掉一个 U+FEFF，其他位置按数据保留。
- 分隔符为单个 Unicode 标量，不得是双引号、CR、LF、BOM。支持逗号、分号、制表符等。引号必须位于字段开头，结束后只能接分隔符、记录结束或输入结束。空格不裁掉。
- 引号外 CR、LF、CRLF 均结束记录，CR 立即提交，下一块开头的配对 LF 跳过。空输入没有行；空行是一列空字符串；末尾分隔符产生空列。
- 三个上限是正的 int32：每条记录最大列数、每条记录最大原始 Unicode 标量数、整个流最多记录数。标量计数包含分隔符、引号、转义及引号内换行，不包含流首 BOM 和外层行尾。表头若存在也占一条记录。非法配置或编码零列触发 Panic。

### 诊断

`Batch` 含 `ok: bool`、`code: string`、`record: int64`、`column: int64`、`rows: List<Row>`。成功时错误码为空，位置均为 0。错误位置从 1 开始，指逻辑记录与字段，不是物理行和字节。遇到解析、截断或超限失败后，同一读取器只返回第一次错误和空行列表；重新读取需创建新读取器。

| code | 原因 |
|---|---|
| unexpected_quote | 未加引号的字段中出现双引号 |
| after_quote | 闭引号后出现其他文本 |
| unterminated_quote | 结束时仍在引号内 |
| too_many_columns | 分隔符开启了超过上限的下一列 |
| record_too_long | 当前记录的下一个字符超过限额 |
| too_many_records | 新记录超过总数上限 |
| finished | 成功结束后再次喂入数据 |

## 依赖和资源边界

同一份 [Wang 源码](../crates/wang-core/stdlib/csvstream.wang) 使用列表、字符串和 Panic，没有其他包依赖、全局初始化副作用、反射根、文件或网络权限。未导入不进入应用模块图；这不代表 VM 宿主或原生链接符号已裁净。解释器、归档、native 和各平台均待集中验收，Wasm 为实验项。

读取器每个字符处理一次，以列表拼接字段；每次调用先将该块拆为字符列表，因此峰值还取决于块大小和本次交付的行。请限制单块文本大小。整段 `parse` 会保留整个输入的拆分和结果，不等于恒定内存的文件读取。见[订单报表](../examples/order_report/README.md)和[边界用例](../crates/wang-core/stdlib/tests/csvstream.test.wang)。
