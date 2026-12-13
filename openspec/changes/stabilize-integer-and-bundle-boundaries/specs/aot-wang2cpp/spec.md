## ADDED Requirements

### Requirement: R18-signed-boundaries — 有符号 64 位整数边界
原生后端 MUST 对 int/int64 表达式按解释器的 64 位补码回绕，使用精确整数比较，不得触发宿主除法异常。

#### Scenario: 溢出与精确比较
- **WHEN** m 为 -9223372036854775808
- **THEN** m / -1、-m 和 m * -1 均为 m，m % -1 为 0，且 m < m + 1，m != m + 1。

#### Scenario: 除数为零
- **WHEN** 执行整数除法或取余且除数为零
- **THEN** 报告 division by zero；独立程序输出诊断到 stderr 并退出 1，native 测试记录失败而非终止整个测试进程。
