# csvstream：分块读取 CSV 与分隔文本

[Windows x64 单块与单行预算局部验证](../openspec/changes/bound-csv-chunk-and-row/verification.md)已通过。 `import csvstream;` 直接使用，不需要工程依赖。适合把文本拆成字符串行，保留编号、前导零和金额精度。包不读取文件，不解释表头，不猜测列类型。与外部 `wang-csv` 的整段对象映射接口独立，不替换或重定向已有依赖。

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

一次解析的文本没有任何双引号、且标量长度允许 `Split` 的尾段计数时，先按换行和分隔符定位完整记录与字段，不创建整块的逐标量字符串数组。仍按 Unicode 标量计量，并按字段及随后分隔符在源文中的顺序判定限额；失败不交付前缀。有引号的文本仍走原解析器。这个分支保留独立字段字符串，也会分配行和字段的临时分段，不是零拷贝；分块 `Reader` 无变化，包不新增 Bytes 能力要求。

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

## 限制单块输入与单行输出

`reader(...)` 的 `max_chars` 约束的是**逻辑记录**，不是本次传入的字符串。对不可信上游可用 `Reader.feed_limited(chunk, max_chunk_chars)` 在拆分数据前先检查**整块**，其计数包含 BOM、外层 CRLF 和多行文本。0 只接收空块。负预算或超限返回失败批次，指向调用前的记录和列，既不消耗前缀也不交付任何行；可以把原文拆小后按顺序重试。预算通过后才按普通 `feed` 解析，包括其永久错误和同批已完成行的语义。若流已失败或结束，原错误或 `finished` 优先。

`encode_row_limited(fields, delimiter, max_chars)` 限制**完整编码行**。计算外层引号、转义多出的引号、分隔符与末尾 CRLF；超限或负预算返回空字符串，不交付半行。一个空字段最少也会输出两个引号和 CRLF，不会与拒绝混淆。非法分隔符和零字段仍属配置错误。

```wang
import csvstream;

fn main() {
    let d = csvstream.reader(",", 2, 8, 1);
    let line = csvstream.encode_row_limited(["A", "🧾"], ",", 9);
    AssertEq(line, "\"A\",\"🧾\"\r\n");
    AssertEq(d.feed_limited(line, 8).code, "chunk_too_long");
    let result = d.feed_limited(line, 9);
    Assert(result.ok);
    AssertEq(result.rows.Get(0).fields.Join("|"), "A|🧾");
    Assert(d.finish().ok);
}
```

以上限额均为 Unicode 标量数，不是 UTF-8 字节数。输入检查前字符串已由调用方持有；分块 Reader 成功读取仍会按本块分配临时字符数组和结果行。输出预检只对已通过原始长度检查且含双引号的字段使用去引号临时串，成功时仍会生成完整编码结果。限制网络包或文件字节数应在解码成文本之前另外执行。

### 诊断

`Batch` 含 `ok: bool`、`code: string`、`record: int64`、`column: int64`、`rows: List<Row>`。成功时错误码为空，位置均为 0。错误位置从 1 开始，指逻辑记录与字段，不是物理行和字节。遇到语法、截断、列数、记录长度或总记录数失败后，同一读取器只返回第一次错误和空行列表；重新读取需创建新读取器。

| code | 原因 |
|---|---|
| unexpected_quote | 未加引号的字段中出现双引号 |
| after_quote | 闭引号后出现其他文本 |
| unterminated_quote | 结束时仍在引号内 |
| too_many_columns | 分隔符开启了超过上限的下一列 |
| record_too_long | 当前记录的下一个字符超过限额 |
| too_many_records | 新记录超过总数上限 |
| invalid_chunk_limit | 单块标量预算为负，可调整后重试 |
| chunk_too_long | 本次块超过单块预算，未消费任何输入 |
| finished | 成功结束后再次喂入数据 |

## 依赖和资源边界

同一份 [Wang 源码](../crates/wang-core/stdlib/csvstream.wang) 使用列表、字符串和 Panic，没有其他包依赖、全局初始化副作用、反射根、文件或网络权限。未导入不进入应用模块图；这不代表 VM 宿主或原生链接符号已裁净。整体验收与其他平台验证另计。

读取器每个字符处理一次，以列表拼接字段；通过单块预算检查后会将该块拆为字符列表，因此峰值还取决于块大小和本次交付的行。请限制单块文本大小。整段 `parse` 会保留整个输入的拆分和结果，不等于恒定内存的文件读取。见[订单报表](../examples/order_report/README.md)和[边界用例](../crates/wang-core/stdlib/tests/csvstream.test.wang)。
