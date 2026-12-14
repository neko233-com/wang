# 共用调用执行计划

VM 和 Cranelift 都用检查后的调用目标及操作数顺序。带接收者的调用先求值接收者，再从左到右对每个实参求值一次。模块限定符（例如 `math.Total(x)` 中的 `math`）不是接收者。扩展方法把接收者当成底层函数的第一个参数；接口仍按对象的运行时类型分派。SIMD 通道立即数不会在运行期再次求值。

`wang func f(a, b)` 同样先在调用者求值参数。目标必须是有 Wang 函数体的自由函数；`extern fn`、方法、扩展方法及内置函数在检查期拒绝。已支持的任务 bool、float64、uint64 参数跨执行流后保留类型及值。这个变更不扩大工作线程可接受的引用类型，不改变调度或失败传播。

Windows 源码构建后验证：

```powershell
cargo test -p wang-core --test executable_call_plan
.\target\debug\wang.exe test tests/checked-calls.test.wang --strict
.\target\debug\wang.exe test tests/checked-calls.test.wang --native --strict
```
