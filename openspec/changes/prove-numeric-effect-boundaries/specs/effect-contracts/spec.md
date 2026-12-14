## ADDED Requirements

### Requirement: 数值无失败证明

`@NoPanic` MUST 拒绝可能产生 NaN 无序诊断的浮点有序比较。整数除法、取模及对应复合赋值，只能在通过已检查宽度证明除数为非零常量时放行；有符号 `-1` 保守拒绝。

#### Scenario: 分母范围不明与浮点有序比较
- **WHEN** 函数用动态或折叠为零的除数，或对浮点数使用有序比较
- **THEN** 以 `E_EFFECT_UNPROVEN` 拒绝契约。

#### Scenario: 非零整数除数
- **WHEN** 整数除法和余数的除数为可证明的常量，例如 `n / (1 + 2)`
- **THEN** 契约通过，VM 和原生结果一致。
