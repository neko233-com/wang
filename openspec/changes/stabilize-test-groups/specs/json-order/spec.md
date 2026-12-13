## ADDED Requirements

### Requirement: ordered-native — 原生有序对象子集
Windows x64 native SHALL 按插入顺序保存对象键，点号按字面量处理；解析 MUST 拒绝截断、非法转义、越界数字和过深嵌套，不得静默截断长字符串或浮点小数。

#### Scenario: 重复与点号
- **WHEN** 对重复键和含点号的键解析、设置和删除
- **THEN** 保留首次插入位置和最后一次写入的值；其余键相对顺序不变。
