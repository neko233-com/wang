## ADDED Requirements

### Requirement: R8-dispatch — 原生接线
Cranelift MUST 按参数顺序调用已实现的同步原语，原子量的内存序参数需正常求值并使用现行强序。

#### Scenario: CAS 和等待
- **WHEN** 执行原子计数与等待组回归
- **THEN** 计数和等待结果与解释器一致。
