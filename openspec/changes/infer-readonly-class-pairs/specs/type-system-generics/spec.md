## MODIFIED Requirements

### Requirement: R8-user-generic-class — 由只读字段推断泛型类 [partial]

一个或两个类型参数的泛型类，每个参数恰好对应一个只读裸参数字段时，MUST 按限定声明和**类型参数声明顺序**排列的具体类型元组生成实例。字段名决定实参归属；VM 与 Cranelift MUST 按**字段声明顺序**分别求值一次，使用相同的受检具体字段和直接 getter。每个字段最多有一个无参数、无注解的同步 getter，其返回声明的槽位 MUST 与所读字段的槽位相同。未证实的类形状和动态边界 MUST 拒绝，不得按擦除对象执行。

#### Scenario: 已知字段决定对象和方法类型

- **WHEN** 用 `new Box { value: 1.25 }` 构造声明 `readonly value:T` 的类，并调用其直接 getter
- **THEN** 读取的类型为 float64，VM 和原生程序同样输出 1.25，无需返回值强制转换。

#### Scenario: 拒绝原本被擦除的类型不匹配

- **WHEN** 用 int32 字段构造对象，再把 getter 的结果赋给 bool，或把对象传给 any
- **THEN** 普通检查拒绝错误赋值与动态逃逸。

#### Scenario: 字段顺序和类型参数顺序分离

- **WHEN** `Entry<K,V>` 先声明 `payload:V` 再声明 `key:K`，构造时先写 int32 的 key 再写 bool 的 payload
- **THEN** 先求值 payload，再求值 key。实例元组为 (int32, bool)，同一声明和元组复用实例，(bool, int32) 不复用该实例。

#### Scenario: 两实参恰好同型也不能跨槽

- **WHEN** `GetKey()->K` 返回 `self.payload`，payload 的声明类型为 V，而两处实参都是 int32
- **THEN** 构造时检查报 `E_GENERIC_CLASS_DECL`，不通过恰好相同的具体类型推翻符号检查。

此范围仅限同步局部推断，允许省略 getter。显式类型实参、可变字段、同一槽位的多个字段、接口、通用方法和约束仍未完成。回归见 `generic_classes.rs`、`generic_class_pairs.rs` 和 `b04-inferred-class-pairs.test.wang`。
