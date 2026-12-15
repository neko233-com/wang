## MODIFIED Requirements

### Requirement: R10-any — 顶层 `any` 与显式下转 [partial]

语言 SHALL 把 `any` 作为用户可写的顶层动态类型：

#### Scenario: R10-any 场景
- **Given** `let boxed: any = 42; let n = boxed as int;`，**When** 运行，**Then** `n == 42`。
- **Given** `let boxed: any = 42; let s = boxed as string;`，**When** 解释器执行，**Then** 报 `cannot cast`；当前未提供动态标签的原生构建 MUST 在生成该程序前报 `E_NATIVE_ANY_STRING: cannot cast ...`。
- **Given** `let boxed: any = new Circle { ... };` 且 `Circle implements Shape`，**When** `boxed as Shape` 并调用接口方法，**Then** 动态分派成功，`Reflect.IsType(boxed, "Shape")` 为 `true`。

#### Scenario: 仅放行已证明的原生字面量

- **WHEN** 无插值字符串字面量已经在当前函数内生成，且 `any` 局部别名仍传递该字面量的同一 SSA 值
- **THEN** 原生 `as string` MUST 保留包括空串、嵌入 NUL 和非 ASCII 在内的原值。不能把寄存器宽度或类型提示当作来源证明。

#### Scenario: 原生缺少字符串来源证明

- **WHEN** 目标是 `string`，来源是未证明的 `any` 参数、字段、容器元素、改写值或其他合流值
- **THEN** 原生编译 MUST 明确拒绝，不能解释其原始字为字符串，也不能静默退回 VM。这个限制不改变普通静态 `string` 路径。

**R10-any 约束与验证依据**

- 任意类型 MUST 可隐式赋给 `any`。
- `any` MUST NOT 隐式赋给具体类型；必须写 `value as T`。
- `any -> T` 下转 MUST 在运行期校验真实类型；失败 MUST 抛 `cannot cast ...`，不得静默变 `0` / 空串。原生只证明上述字面量子集；其余 `any -> string` 的构建期拒绝不是完整动态检查。
- `Reflect.IsType(value, "T")` SHALL 作为下转前探测；支持原始类型、容器、`ReadOnly*`、类名、接口名与 `"any"`。
- 内部泛型擦除占位 MUST 使用 `Type::TypeParam`，不得复用 `Type::Any`；`TypeParam` 保持双向兼容。

- 依据：`crates/wang-core/src/types.rs`（`Type::Any` / `Type::TypeParam`）、`checker.rs`（`assignable` / `castable`）、`interp.rs`（`cast_value` / `checked_any_cast`）、`builtins.rs`（`Reflect.IsType`）
- 回归：`any_requires_an_explicit_downcast`、`any_does_not_flow_back_implicitly`、`any_downcast_is_checked_at_runtime`；`build/design-test.wang` 与 `build/design-iface.wang` 解释器/AOT 输出一致。
