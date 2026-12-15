# yamlconfig：应用配置读取

用 [Wang 源码](../crates/wang-core/stdlib/yamlconfig.wang) 解析单份配置，通过现有 Json API 读取。无需外部依赖，不新增宿主原语。正式 `Yaml.Parse` 和 `Yaml.Stringify` 不变。

```wang
import yamlconfig;

fn main() {
    let cfg = yamlconfig.parse("shop:\n  currency: CNY\n  price: '19.99'\n");
    Io.Println(Json.AsString(Json.Get(cfg, "shop.price")));
}
```

## parse(text: string) -> json

序列项的短横线后可用 ASCII 空格或水平制表符作为分隔，例如 `-\tname: hero`（`\t` 表示一个制表符）；续行仍必须用空格，按首键的 Unicode 标量列对齐，不使用编辑器的视觉制表位。这个规则不放宽行首缩进。 示例见[原订单模块的定向入口](../examples/order_report/yaml-separators.wang)。

- 两个入口都把文档最开头的一个 U+FEFF（UTF-8 BOM 解码后的字符）当作编码标记。例如带标记的 `atlas: hero.png` 可直接用 `atlas` 读取，不会产生带隐藏前缀的键。若首键或根文本本来就需要这个字符，请用引号包住，例如 `"\uFEFFatlas": hero.png`。引号内、普通值中及后续行里的 U+FEFF 不会被删除。
- 根从第 0 列开始。支持映射、序列、序列中的行内首键、独立标量，以及空集合 `[]` 和 `{}`。同一层只能有一种容器，缩进使用空格，最多 64 层。允许独立的文档起止行 `---` 和 `...`。
- 行首或 ASCII 空格、水平制表符之后的 `#` 开始注释，引号内和 URL 片段中的井号保留。单引号内用两个单引号表示一个；双引号按 JSON 转义。映射键按字面文本处理，不拆分点号。
- 两个入口在行、序列项、映射键和值的边界只去掉 ASCII 空格和水平制表符，不会去掉不换行空格（U+00A0）、全角空格（U+3000）等内容。行首缩进仍不能使用制表符。例如 Wang 字符串 `"label: \u{3000}茶\u{3000} # title"` 读出的值保留茶字两侧的全角空格；`"enabled: true\u{00a0}"` 读出字符串而非布尔值。
- **迁移**：旧版会像 `string.Trim()` 一样裁去首尾的 Unicode 空白。仅用于排版的字符请改用 ASCII 空格。若要兼容新旧版本并保留字面内容，请用引号包住完整键或值。两个键是否重复按解码后的原文比较：`k` 与末尾带 U+00A0 的 `k` 不同。
- 空文档、空值、`~`、`null` 为空。布尔和 null 接受全小写、首字母大写或全大写。无多余前导零的十进制数支持符号、小数和指数。编号、金额和大整数建议加引号以保持原文。
- 重复键、非法缩进、混合容器、多文档、标签、锚点、别名、块标量和非空流式集合不支持。结构错误通过 Panic 给出行号；数字和双引号解码失败沿用 Json 错误。不是通用 YAML 读写器。
- 不自行读文件、启动网络或读取环境。受限项目应授权包和使用到的 Json、List、Map、Bytes、Panic、ToString 等能力。没有导入时无需加载包源码；实际跨后端输出和产物裁剪留到集中验收。

## parse_number_text(text: string, max_chars: int32, max_line_chars: int32) -> NumberTextResult

在配置里，`price: 4.20` 经默认 `parse` 会读成浮点数，`+42` 会读成整数 42。需要保留小数位、符号、指数或大整数原文时，显式使用这个入口：

```wang
import yamlconfig;

fn main() {
    let result = yamlconfig.parse_number_text("price: 4.20\ncount: 18446744073709551616", 64, 32);
    Assert(result.ok);
    AssertEq(Json.AsString(Json.Get(result.value, "price")), "4.20");
    AssertEq(Json.AsString(Json.Get(result.value, "count")), "18446744073709551616");
}
```

- 所有识别为十进制数的值均作为普通 JSON **字符串**返回，不先转浮点或整数。保留数字本身，不保留注释、外层分隔空白、引号风格或对象键序。布尔、null、集合与原有字符串规则不变。字段范围和格式仍应由调用者验证；两个入口对分隔空白的处理相同，订单示例仍要求标识首尾不含空白。
- `max_chars` 按原始文档的 Unicode 标量数计，包括每个 CR 和 LF。`max_line_chars` 包括行首缩进和注释，不含行尾；CRLF、单独 CR、单独 LF 均换一行。两个上限均包含端点，可为零。文档开头的 BOM 对原始文档和第一行的预算各计一个标量，不额外占一行。
- 先拒绝负预算（`invalid_limit`），再检查整份文档（`document_too_long`），最后检查首个超长行（`line_too_long`）。预算失败返回 `ok=false`、相应 `code`、`value=null`；仅行超限时 `line` 为从 1 开始的行号，否则为 0。可用调整后的预算重试，没有部分结果。成功时 `ok=true`、`code=""`、`line=0`；空文档也能成功返回 null。
- 预算针对已读入内存的字符串，不是文件大小、内存或输出字节的限制。超过文档预算时不分行；必要时预检行长会创建文档的 UTF-8 字节副本。结构错误仍使用 `parse` 原有的 Panic 和 JSON 诊断，不能用预算结果代替语法错误捕获。

[Windows 局部验证](../openspec/changes/preserve-config-number-text/verification.md)：配置包与原订单示例的 VM、原生用例已通过，其他平台和整库未签收。

[包用例](../crates/wang-core/stdlib/tests/yamlconfig.test.wang) · [应用示例](../examples/tests.test.wang)
