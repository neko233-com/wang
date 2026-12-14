## Context

`parse_let` 需要等号；`check_stmt` 在声明局部绑定前检查其值。`StructLit` 检查字段重名、缺失、未知类型以及初始化值类型，因此 match 中独立的构造分支也各自被检查。`parse_global` 则允许显式类型声明省略初始化，交给 `defaultable`。

VM `default_value` 对 memview、Channel、Task、Cancellation、Rc/Arc/Weak、Arena/ArenaRef 返回内部 Void 值。这不是该声明类型的默认值。对应 AOT 类型无统一可用的默认实例。复查裸指针允许表示空地址，故不将其纳入这个规则；动态 `any` 也不改语义。

## Decisions

在共享 checker 的 `defaultable` 增加确定的无默认实例的类型分支，以全局声明段报 `E_GLOBAL_INIT_REQUIRED`。不添加隐式构造动作。已有 class/enum 专项诊断保留。

## Risks / Trade-offs

用户原本把无效占位声明当成延后赋值的暂存槽会被拒绝，需改为显式初始化或调用参数。已支持标量和集合保留原默认语义；这不证明全局初始化依赖顺序、递归初始化、反射零构造或尚未支持的后端句柄存储。
