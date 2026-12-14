# 共用赋值与位置计划

VM 与 Cranelift 从已检查的目标区分局部变量、模块全局变量、对象字段和索引。模块限定名不是对象接收者。两个后端先完成值计划，再定位并写回。

- `base()[index()] = rhs()` 的顺序是 `rhs → base → index`。
- `base()[index()] += rhs()` 的顺序是 `base → index → rhs → base → index`。第一次读取，第二次写入，两个位置可能不同。
- 计算失败时不会执行第二次定位或写入。普通的整数收窄、字符串别名、只读目标检查保持原规则。

这里的“位置”是定位所需的表达式，不是已取得的地址或可逃逸引用。跨异常的资源清理以及一般表达式存储表示仍未统一。

Windows 验证：

```powershell
cargo test -p wang-core --test executable_store_plan
.\target\debug\wang.exe test tests/checked-stores.test.wang --strict
.\target\debug\wang.exe test tests/checked-stores.test.wang --native --strict
```
