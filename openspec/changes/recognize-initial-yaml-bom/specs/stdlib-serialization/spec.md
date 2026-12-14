## ADDED Requirements

### Requirement: R13-yaml-initial-bom — 文档起始标记

`yamlconfig.parse` 和 `parse_number_text` MUST 仅在原始文档的第一个 Unicode 标量是 U+FEFF 时，在解析首行缩进、注释、文档标记、映射、序列和标量前跳过这一个标量。不得把同一行之后的 U+FEFF、引号内或后续行中的 U+FEFF 一并删除。原文预算依 R12 仍计入这个标量；行号、重复键、数字转换与单文档限制不变。

#### Scenario: 图集键和重复项

- **WHEN** 带起始标记的文档第一行是 `atlas: hero.png`
- **THEN** 读取 `atlas` 返回 `hero.png`，键名不含标记。第二行若也定义 `atlas`，仍按第 2 行重复键拒绝。

#### Scenario: 标记属于预算而不属于数字

- **WHEN** `parse_number_text` 读取 U+FEFF 后紧接 `+1.00` 的单行文本
- **THEN** 文档上限 5 时返回 `document_too_long`；文档上限 6、行上限 5 时返回第 1 行的 `line_too_long`；两者都为 6 时保留字符串 `+1.00`。
