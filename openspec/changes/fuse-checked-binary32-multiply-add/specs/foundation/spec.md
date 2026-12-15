## ADDED Requirements

### Requirement: F1 显式 binary32 融合乘加

普通已检查的 `Math.Fma32(a,b,c)` MUST 接收三个 `float32` 值，各求值一次且从左到右。有限操作数按精确 a×b+c 一次舍入到 binary32，采用最近偶数、渐进下溢，溢出为带符号无穷；结果先成为 `float32` 再接受上下文提升。它保持现有 Math 授权，不改变普通乘加或 effect 资格。

#### Scenario: 只在最后舍入
- **WHEN** 精确乘积与 c 相消，或 c 使精确和越过 binary32 的舍入中点
- **THEN** VM 与 Cranelift MUST 按未舍入的乘积求和，最后舍入一次，不先把中间结果舍入到 binary32 或 binary64

#### Scenario: 零的符号与最小正规边界
- **WHEN** 有限乘积与 c 精确抵消、两项均为带符号的零，或舍入到零或由次正规进位为正规
- **THEN** 精确抵消为正零；两个负零相加保留负零，其余零和为正零；非零结果下溢到零保留其精确符号，进位遵循最近偶数

#### Scenario: 无穷与规范 NaN
- **WHEN** 输入是任意 NaN、零乘无穷，或无穷乘积与相反符号的无穷相加
- **THEN** MUST 返回正 quiet NaN，binary32 位为 `0x7fc00000`；其余无穷按 IEEE 符号规则保留
