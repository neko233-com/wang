## Why
编译器错误地接受可能因为 NaN 失败的浮点有序比较，却拒绝已检查常量除数的整数计算。

## What Changes
用共享的已检查整数表示验证除数；对浮点有序比较保守拒绝 NoPanic。

## Capabilities
### Modified Capabilities
- effect-contracts: 数值无失败边界。

## Impact
只影响编译期 NoPanic 证明，不改变表达式执行语义。
