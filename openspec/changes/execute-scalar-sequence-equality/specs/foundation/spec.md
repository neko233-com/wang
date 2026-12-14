## ADDED Requirements

### Requirement: F1 Checked scalar sequence equality

VM 与 Cranelift MUST 对类型完全相同的具体标量数组与 List 使用同一等值计划。两侧从左到右各求值一次；同一存储相等，非别名比较长度与对应元素。不等值取相等结果的反值。本范围仅限布尔、整数、名义枚举、浮点和字符串元素。

#### Scenario: Independent allocation and mutation
- **WHEN** 分开分配的同类型数组或列表有相同长度和元素
- **THEN** 两端都判断相等；改变任一元素、次序或长度会改变结果。

#### Scenario: Floating signed zero and NaN
- **WHEN** 不同存储的对应元素是正零和负零，或任一为 NaN
- **THEN** 零按 IEEE 等值，NaN 不相等；同一存储仍通过别名检查。
