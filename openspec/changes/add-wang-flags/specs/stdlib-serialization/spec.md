## ADDED Requirements

### Requirement: R9-json-scalar-kinds — 标量类型与有符号整数
解释器、native 与 wang2cpp 的 `Json.Type` MUST 区分 `bool`、`int` 与 `float`。JSON 整数在有符号 64 位范围内 MUST 可精确解析、读取和写回；负零字面量 `-0` 按解释器视为浮点数。

#### Scenario: 业务数量与数字边界
- **WHEN** 读取数组 `[true,1,1.0,1e0,-0,-9223372036854775808,9223372036854775807]`
- **THEN** 标签依次为 bool、int、float、float、float、int、int，末两项通过 Json.AsI64 读取及 Json.Stringify 写回均不损失精度。
