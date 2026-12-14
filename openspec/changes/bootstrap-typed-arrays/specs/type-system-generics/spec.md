## ADDED Requirements

### Requirement: R-array-parity — 数组、列表与自举消费者
在支持这些集合操作的目标上，Cranelift MUST 对照解释器支持字符串数组 Join 操作，浮点和布尔元素的 Pop 与 Remove 恢复实际类型。数组和列表的越界读写、Insert、Remove 及空 Pop 不得用零值或无操作代替运行时错误。

#### Scenario: 删除元素与数组连接
- **WHEN** 字符串 Split 后 Join，或取出浮点数及布尔元素
- **THEN** Cranelift 原生产物与解释器一致，不退回 VM。

#### Scenario: 无效索引拒绝
- **WHEN** 下标越界、在长度以外插入、取空集合尾项
- **THEN** 解释器与 Cranelift 均非零退出，并报告越界或空集合。
