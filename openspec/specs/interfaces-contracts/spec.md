# interfaces-contracts — `interface`、`implements` 与运行时动态分派

## Purpose

> 范围：接口声明语法、显式实现校验、接口值可赋值性、解释器/AOT 的运行时类分派、容器中的接口值。
> 不含：接口字段、默认方法体、泛型接口、结构化类型（鸭子类型）；这些需要独立规格。
> 实现：`crates/wang-core/src/lexer.rs`、`parser.rs`、`ast.rs`、`checker.rs`、`interp.rs`、`codegen.rs`、`wang2cpp_runtime.hpp`；示例 `examples/interface.wang`；文档 [`../../../docs/interface.md`](../../../docs/interface.md)。

## 总览

| 需求 | 主题 | 状态 |
|---|---|---|
| R1-syntax | 接口声明与 `implements` 语法 | [implemented] |
| R2-checking | 实现完整性、类型命名空间与可赋值性 | [implemented] |
| R3-dispatch | 解释器按运行时类键分派 | [implemented] |
| R4-aot | wang2cpp 接口分派与解释器一致 | [implemented] |
| R5-container | 接口值进入 `List` 等容器 | [implemented] |
| R6-boundaries | 不支持的接口形态 | [planned] |

---

## Requirements

### Requirement: R1-syntax — 接口声明与 `implements` 语法 [implemented]

`interface Name { fn method(params) -> Type; ... }` MUST 是顶层项，可带 `pub` 与注解；接口方法 MUST 只写签名、不得有方法体；类 MUST 用 `class Name implements A, B { ... }` 声明实现，多个接口以逗号分隔；跨模块接口 MUST 用 `module_alias.Interface` 点号限定（与类型位置一致）。

#### Scenario: R1-syntax 场景
- **Given** `interface Shape { fn area() -> f64; }` 与 `class Circle implements Shape { ... }`，**When** `wang check`，**Then** 检查通过。
- **Given** `interface Bad { fn x() -> i32 { return 1; } }`，**When** 解析，**Then** 诊断含 `interface methods cannot have a body`。

**R1-syntax 约束与验证依据**

- 依据：`lexer.rs`（`TokenKind::Interface` / `TokenKind::Implements`）、`ast.rs`（`Item::Interface`、`InterfaceDecl`、`StructDecl.implements`）、`parser.rs::parse_interface`
- 约束：接口方法带 body MUST 报 `interface methods cannot have a body`；接口名与类名共享模块类型命名空间。
- 约束：`implements` 列表中的接口 MUST 已声明，未知接口名在检查期报错。

### Requirement: R2-checking — 实现完整性、类型命名空间与可赋值性 [implemented]

实现类 MUST 为接口的每个方法提供同名、同参数类型、同返回类型的公开方法；`void` 省略与显式 `-> void` MUST 归一化后比较；类 MUST 仅通过显式 `implements` 才可赋值给接口类型；接口方法调用 MUST 按接口签名做参数与返回值检查。

- 依据：`checker.rs`（`InterfaceDef`、`register_interface`、`verify_implements`、`assignable_to`、`Res::InterfaceMethod`）
- 约束：缺少方法、参数数量/类型不符、返回类型不符 MUST 在检查期报错，不得留到运行时。
- 约束：重复接口名、接口内重复方法名 MUST 报错。
- 约束：未声明 `implements` 的类即使方法签名相同也 MUST NOT 赋值给接口（无结构化类型）。

#### Scenario: R2-checking 场景
- **Given** `class Rect implements Shape` 缺少 `area`，**When** `wang check`，**Then** 报缺少接口方法，退出码非 0。
- **Given** `class Foo { fn area() -> f64 { ... } }` 未声明 `implements Shape`，**When** 把 `Foo` 赋给 `Shape`，**Then** 类型检查失败。

### Requirement: R3-dispatch — 解释器按运行时类键分派 [implemented]

接口方法调用 MUST 按接收者的运行时类键分派，而不是按静态接口类型；解释器 MUST 在调用时解析 `<class_key>::<method>` 并执行实现类的方法。

- 依据：`interp.rs`（`Res::InterfaceMethod` 取 `obj.key` 拼方法键）
- 约束：接收者运行时类未提供该方法时 MUST 报运行时错误，不得回退到其他同名方法。
- 约束：接口值作为参数、返回值与局部变量传递时 MUST 保留运行时类键。

#### Scenario: R3-dispatch 场景
- **Given** `Shape s = Circle { r: 2.0 }`，**When** `s.area()`，**Then** 调用 `Circle::area` 并输出 `12.56636`。
- **Given** 同一接口变量先后指向 `Circle` 与 `Rect`，**When** 调用 `area()`，**Then** 两次分别走各自实现。

### Requirement: R4-aot — wang2cpp 接口分派与解释器一致 [implemented]

wang2cpp MUST 为每个接口方法生成按 `recv.cls` 匹配实现类的分派辅助函数；AOT 产物的接口调用结果 MUST 与解释器逐字节一致。

- 依据：`codegen.rs::emit_interface_dispatch` / `interface_helper`、`wang2cpp_runtime.hpp`
- 约束：分派辅助 MUST 覆盖检查期收集到的全部实现类；遗漏实现类视为代码生成缺陷。
- 约束：AOT 产物不得把接口调用静态绑定到某个具体类。
- 实测：`examples/interface.wang` 解释器与 AOT 均输出 `circle:12.56636` / `rect:12.0`。

#### Scenario: R4-aot 场景
- **Given** `examples/interface.wang`，**When** `wang build --target native` 并运行产物，**Then** stdout 与 `wang run` 一致，退出码 0。

### Requirement: R5-container — 接口值进入 `List` 等容器 [implemented]

`List<T>` MUST 接受实现了 `T` 接口的类实例；`list.get(index)` MUST 返回接口类型的值；对取出的值调用接口方法 MUST 继续按运行时类分派。

- 依据：`checker.rs`（容器元素可赋值性走 `assignable_to`）、`builtins.rs`（`List.get/set`）、`interp.rs` / `codegen.rs`（容器元素保留对象类键）
- 约束：`list.get` 越界 MUST 报 `get index out of bounds`；`list.set` 越界 MUST 报 `set index out of bounds`。
- 实测：`List<Shape>` 装入 `Circle`，`list.get(0).area()` 在解释器与 AOT 均输出 `area=12.56636`。

#### Scenario: R5-container 场景
- **Given** `var shapes: List<Shape> = []; shapes.push(Circle { r: 2.0 });`，**When** `shapes.get(0).area()`，**Then** 输出 `12.56636`。

### Requirement: R6-boundaries — 不支持的接口形态 [planned]

接口字段、默认方法体、泛型接口、接口继承、结构化类型 MUST 在实现前保持不支持并显式报错；不得静默接受后忽略。

- 依据：`parser.rs::parse_interface` 当前只接受方法签名；`checker.rs` 无字段/默认体/泛型接口分支
- 约束：新增上述任一形态前 MUST 先补本规格与测试，不得先写解析再补文档。
- 约束：接口不参与 AOT 热更；AOT 侧接口表在编译期固定。

#### Scenario: R6-boundaries 场景（目标）
- **Given** `interface Box<T> { ... }`，**When** 解析，**Then** 报泛型接口暂不支持；**Given** 接口字段声明，**Then** 报接口不允许字段。
