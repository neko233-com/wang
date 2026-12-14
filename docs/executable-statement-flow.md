# 共用语句控制流

VM 与 Cranelift 使用同一个已检查的结构化语句 IR。条件保留检查后的布尔表达式；分支两侧及循环体各自有词法作用域。检查后的函数按需缓存该 IR，热更重新检查的同名函数不会复用旧函数体。

- `while` 的 `continue` 重新求值条件，区间 `for` 的 `continue` 先步进。二者的 `break` 都只退出其绑定的循环；`return` 退出函数。
- 区间为左闭右开，先求值起点，再求值终点，每个只执行一次，即使没有任何迭代。以检查后的有符号或无符号整数类型比较；循环变量和临时计数器不污染外部作用域。
- `wang ir … --json` 仍是原格式的只读投影，不运行用户初始化，不是可执行字节码，也不提供跨版本稳定的节点编号。

边界：普通调用使用[共用调用计划](checked-call-execution.md)，赋值使用[共用位置计划](checked-store-execution.md)，一般表达式存储及错误展开尚未统一；本阶段不宣称 F1 已全部统一。无语法、ABI 或后端变化。

[受检标量寄存器 VM](scalar-register-vm.md)从这一模型降低有限函数体并实际执行；不受支持的路径仍消费共用语句 IR。

从源码构建后的 Windows x64 对照：

```powershell
cargo test -p wang-core --test executable_statement_flow
.\target\debug\wang.exe test tests/statement-flow.test.wang --strict
.\target\debug\wang.exe test tests/statement-flow.test.wang --native --strict
```
