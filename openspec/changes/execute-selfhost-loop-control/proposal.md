## Why
自解析器已经生成赋值与循环控制节点，求值器却拒绝它们，无法解释自身常用的计数循环。

## What Changes
支持局部可写变量、整数取余、一元运算和循环控制。加入阶段一致性样例。

## Capabilities
### New Capabilities
- selfhost-subset: 纯 Wang 子集的执行语义。

## Impact
涉及 selfhost 子集、验证与 Windows MSVC CLI 主栈预留；不引入主语言语法、外部依赖或编译器自举声明。
