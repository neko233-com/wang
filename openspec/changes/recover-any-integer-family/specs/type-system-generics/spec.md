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

#### Scenario: 已证明的原生类实例和接口

- **WHEN** 当前函数内的普通类构造或已解析的 `Reflect.New` 产生具体实例，擦除后的局部仍持有同一 SSA 定义
- **THEN** 原生下转 MUST 只允许该实例的项目内完整类键，或该类显式实现的完整接口键。源码显式下转目标和上下文结果都必须成立；不能只比较显示名。

#### Scenario: 缺失或不匹配的原生类来源

- **WHEN** 原生 `any` 到普通类或接口的下转缺少该构造证明，或实际项目键与所需键不匹配
- **THEN** 生成对象前 MUST 报 `E_NATIVE_ANY_CLASS: cannot cast ...`，不得通过读取未知运行时字来探测类型，不得静默切换到 VM。参数、字段或不同值的合流不凭声明类型获得证明。

#### Scenario: 已擦除整数恢复目标族

- **WHEN** 真实值是有符号或无符号整数，能无损表示为 `any` 显式下转写明的目标整数类型
- **THEN** VM MUST 返回目标族的整数并保留数学值。`uint8` 的 255 可恢复成 `int16` 与有符号数比较；`int32` 的 127 可恢复成 `uint8` 与无符号数比较。经具体类型的 `List` 写入再读出仍使用目标族。

#### Scenario: 保留有符号性和宽度边界

- **WHEN** 恢复会改变数学值，例如负数到无符号目标或高位为 1 的 `uint64` 到 `int64`
- **THEN** VM MUST 保留既有 `cannot cast` 失败路径。不得把无符号高位解释成符号位，也不得截断。浮点、枚举及其他来源不因本规则成为整数。

#### Scenario: 局部整数字面量原生下转

- **WHEN** 当前函数内的有符号或无符号整数字面量经局部绑定擦除为 `any`，直接读取或经直接别名读取时仍为原始 SSA 定义，且数值在源码写明的整数目标范围内
- **THEN** 原生下转 MUST 保留原值。检查以显式下转的目标宽度为准，而不是后续存储的宽度。该规则不改变静态整数显式转换的截断语义。

#### Scenario: 缺少整数来源或超出范围

- **WHEN** 下转至整数的 `any` 来自未证明的形参、间接值、改写或合流，或已知数值超出显式目标宽度
- **THEN** 原生构建 MUST 在发出对象前报 `E_NATIVE_ANY_INT: cannot cast ...`，不得按机器字猜测类型、截断动态值或静默转入 VM。

**R10-any 约束与验证依据**

- 任意类型 MUST 可隐式赋给 `any`。
- `any` MUST NOT 隐式赋给具体类型；必须写 `value as T`。
- `any -> T` 下转 MUST 在运行期校验真实类型；失败 MUST 抛 `cannot cast ...`，不得静默变 `0` / 空串。原生只静态证明上述字符串字面量、整数字面量和类构造子集；其余字符串、整数、类或接口下转的构建期拒绝不是完整动态检查。
- `Reflect.IsType(value, "T")` SHALL 作为下转前探测；支持原始类型、容器、`ReadOnly*`、类名、接口名与 `"any"`。
- 内部泛型擦除占位 MUST 使用 `Type::TypeParam`，不得复用 `Type::Any`；`TypeParam` 保持双向兼容。

- 依据：`crates/wang-core/src/types.rs`（`Type::Any` / `Type::TypeParam`）、`checker.rs`（`assignable` / `castable`）、`interp.rs`（`cast_value` / `checked_any_cast`）、`builtins.rs`（`Reflect.IsType`）
- 回归：`any_requires_an_explicit_downcast`、`any_does_not_flow_back_implicitly`、`any_downcast_is_checked_at_runtime`；`build/design-test.wang` 与 `build/design-iface.wang` 解释器/AOT 输出一致。

#### Scenario: The outer runtime tag cannot restore a checked identity

- **WHEN** an explicit cast or contextual assignment tries to recover an unproven contained nominal or ownership/view type or a function signature from an erased value or slot
- **THEN** checking reports `E_ERASED_TYPE_IDENTITY` at the source operand rather than granting a type from the outer tag. Dedicated typed-channel and async-view rules keep their own diagnostics.
- Direct class/interface recovery from `any` still requires runtime evidence of the exact declaration or implementation. Concrete typed flows, byte buffers and existing scalar-only compatibility paths are not changed by this rule; it does not introduce reified runtime type tags for general aggregates.

