## ADDED Requirements

### Requirement: R18-yaml-plain-scalars — 原生平面映射的布尔值和整数

Windows x64 自链接程序的 `Yaml.Parse` 读取不带尾注释的单行普通值时，MUST 将完整的 `true`、`True`、`TRUE`、`false`、`False`、`FALSE` 转为 JSON 布尔值，并将完整匹配 `[+-]?(0|[1-9][0-9]*)` 的十进制数转为有符号 64 位 JSON 整数。转换不可舍入、截断、饱和或退回文本。此原生子集与 R6 的 VM 路径共用公开值语义，不承诺覆盖 VM 的全部无符号范围。

#### Scenario: 以公开 JSON 入口消费普通配置

- **WHEN** 配置包含开关、正负数、零、带显式正号的整数或有符号 64 位端点
- **THEN** `Json.Type` 返回 `bool` 或 `int`，对应 getter 与单值序列化保留该值；`false` 不是 null，`-0` 和 `+0` 都是整数零。

#### Scenario: 标识符和引号中的内容不是开关或整数

- **WHEN** 值是 `tree`、`flame`、`TrUe`、`16px`、`007`、`+007`、`-007` 或 R17 中的双引号文本
- **THEN** 结果是字符串；不按首字母、位数或数字前缀猜测类型，不重解析双引号中的值。

#### Scenario: 十进制整数超过原生表示范围

- **WHEN** 普通值满足上述十进制文法但超过有符号 64 位范围
- **THEN** 原生转换报 `cannot convert yaml:`，不交付部分映射。VM 可表示更大的正整数，不能据此认定输入是非法 YAML。
