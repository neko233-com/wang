## ADDED Requirements

### Requirement: R11-yaml-number-text — 配置数字原文转 JSON

`yamlconfig.parse_number_text(text, max_chars, max_line_chars)` MUST 与现有 parse 共用结构和十进制词法规则。所有被识别为数字的值，无论在根、映射、序列或紧凑映射中，直接保留为 JSON 字符串，不经数值转换。保留正负号、整数位、小数末尾零、指数大小写和符号，不保留独立于值的分隔空白或注释。非数字值、重复键和语法错误的原有语义不变。默认 parse 仍按 JSON 数字解码。

#### Scenario: 同一份配置按调用意图返回不同类型

- **WHEN** 读取 `+42` 和 `4.20`，再经普通 JSON 序列化并读回
- **THEN** 新入口保留字符串 `"+42"` 与 `"4.20"`，默认入口分别为整数和浮点数。

### Requirement: R12-yaml-admission — 配置预检与重试

新入口 MUST 在解析前按顺序检查非负预算、原始文档 Unicode 标量数、每行原始标量数。任一项失败返回 `{ok:false, code, line, value:null}`，错误码依次为 `invalid_limit`、`document_too_long` 或 `line_too_long`。仅行超限时报告从 1 开始的首个行号，其他情况 line 为 0。文档计入全部 CR 与 LF；行计入缩进和注释但不含行尾。CRLF 算一次换行，单独 CR 或 LF 也各换一行。成功时 ok 为真、code 为空、line 为 0，value 为普通 JSON；空文档的合法 null 与拒绝可区分。

#### Scenario: 先拒绝，再以足够的预算重试

- **WHEN** 文档内有非 ASCII 字符、混合换行和注释，第一遍预算只差一个标量，第二遍足够
- **THEN** 第一遍不暴露部分值，第二遍返回整份文档。超出文档预算时不创建整文档字节副本或分行数组。
