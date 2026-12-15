# 编译期效果契约

## Purpose

为普通同步函数提供保守的、在生成代码之前执行的 Wang 语言级效果检查。契约不构成机器码、操作系统或外部宿主的实时性保证。

## Requirements

### Requirement: 效果注解不是可忽略的元数据

生成代码之前，编译器 MUST 检查所有模块中的 `@NoAlloc`、`@NoBlock`、`@Pure`、`@Deterministic` 和 `@NoPanic`。仅允许无参数的普通同步函数声明，多项契约逐项检查。不可证明的契约 MUST 报错并定位注解。

#### Scenario: 错误目标和不可用保证

- **WHEN** 效果注解带参、放在非普通函数声明上，或使用尚无法验证的 `@MainThread`、`@ThreadSafe`、`@HotReloadable`
- **THEN** 检查失败，报告 `E_EFFECT_TARGET`、`E_EFFECT_ARGUMENTS` 或 `E_EFFECT_UNSUPPORTED`；无关的用户注解仍按原规则处理。

#### Scenario: 不生成实例也检查泛型类成员

- **WHEN** 未使用或只在源码中保留的泛型类，其字段或方法带有 `@Deterministic` 等效果注解
- **THEN** 检查器报告 `E_EFFECT_TARGET`，定位原始注解，不因缺少可执行成员而忽略契约。

### Requirement: 传递验证而不信任声明

检查器 MUST 依据解析后的函数标识检查函数体、实参及所有普通直接调用，包括跨模块调用和没有注解的辅助函数。不能仅凭名称或被调用方的注解放行。分析覆盖所有分支，不假定死代码永不执行。无法验证的操作、递归与超过 64 层的静态调用链 MUST 以 `E_EFFECT_UNPROVEN` 拒绝。

#### Scenario: 跨模块副作用

- **WHEN** 带 `@Pure` 的函数经未标注函数调用其他模块的输出操作
- **THEN** 即使该入口未被 main 引用也必须拒绝，并报告调用路径和无法验证的操作。

#### Scenario: 可证明的计算

- **WHEN** 同步普通函数仅对整数和布尔值执行本地计算、分支以及已证明的直接调用
- **THEN** 五项契约可以同时成立，局部变量可变不等同于写入外部状态。

### Requirement: 白名单的证明边界

允许的基础值为整型、布尔、枚举和 int32x4；允许基础计算及纯向量寄存器操作，不允许访问外部可变状态、任务、间接调用、FFI 或未审计的宿主原语。检查器 MUST 拒绝不在证明范围内的表达式和类型。只约束 Wang 语义，不计 VM 运行自身的内部存储、宿主资源耗尽或调用者已占用的栈。

#### Scenario: 各契约额外限制

- **WHEN** `@NoAlloc` 使用字符串，`@NoBlock` 进入循环，`@Deterministic` 使用浮点，或 `@NoPanic` 进行未经证明的除法、取模或浮点有序比较
- **THEN** 拒绝对应契约。其余契约仅在各自的白名单内放行；`@Pure` 不代表一定返回或不会失败。

#### Scenario: 固定种子与外部取消

- **WHEN** 同一个受检内核接受显式种子并正常完成
- **THEN** 相同输入得到相同结果；本契约不保证外部取消时的完成状态或任务调度顺序。

### Requirement: 数值无失败证明

`@NoPanic` MUST 拒绝可能产生 NaN 无序诊断的浮点有序比较。整数除法、取模及复合赋值仅在除数是按已检查宽度的非零常量时放行；有符号 `-1` 保守拒绝。已检查的具体 float32/float64 除法、取模和相应局部复合赋值 MUST 不因除数可能为零被拒绝；IEEE 值不构成 Wang 失败。操作数及被调用函数仍须逐项通过证明。

#### Scenario: 分母范围不明与浮点有序比较
- **WHEN** 函数用动态或折叠为零的整数除数，或对浮点数使用有序比较
- **THEN** 以 E_EFFECT_UNPROVEN 拒绝契约。

#### Scenario: 非零整数除数
- **WHEN** 整数除法和余数的除数为可证明的常量，例如 `n / (1 + 2)`
- **THEN** 契约通过，VM 和原生结果一致。

#### Scenario: 具体浮点除数可以为零
- **WHEN** 已检查的浮点零参与除法、取模或局部复合赋值，且操作数计算无可见的 Wang 失败
- **THEN** NoPanic 契约可以通过，执行保留既有的无穷、NaN 或带符号零语义；通过契约不承诺得到有限值。

### Requirement: Allocation-free checked float32x4 values

`@NoAlloc` MUST permit a checked by-value `float32x4` local, argument or return when the function and direct callees only use proven value operations. Admission does not extend to SIMD memory operations, buffers or other effect contracts. This constrains Wang-language heap allocation, not interpreter bookkeeping or operating-system resources.

#### Scenario: Vector-only position integration
- **WHEN** an ordinary checked function and its direct helper construct, multiply, add and extract a fixed lane from by-value float32x4 registers
- **THEN** NoAlloc checking accepts it without widening the other effect gates, and the representative Windows standalone workload has zero Wang arena allocation events.

#### Scenario: A SIMD memory operation in a direct helper
- **WHEN** an annotated caller reaches a helper that reads or writes a SIMD byte buffer
- **THEN** checking rejects the annotated call graph before execution.

### Requirement: 受检整数值结果进入确定性计算

仅 `@Deterministic` MUST 允许普通同步函数构造、局部使用和返回含 1–4 个 int32 字段的扁平非泛型值结构，按受检限定键和声明读取 int32 字段。只新增实际输入与输出互为 int32、int64 且计算位宽与目标一致的显式整数转换。所有初始化式、字段来源、转换操作数和直接调用仍 MUST 递归检查。不得由此许可值结构形参、字段写、类、嵌套、动态值、浮点、全局状态或其他效果。

#### Scenario: 跨包值记录与同名类

- **WHEN** 调用者和依赖各有同名声明，受检调用返回依赖中的纯 int32 值结构
- **THEN** 依据实际返回类型检查字段；若依赖返回的是同名类，不得借用调用者的值结构证明。

#### Scenario: 未读取的字段和间接产生的值

- **WHEN** 构造中未被读取的字段或转换的操作数来自时钟，或者字段读取的整个来源会执行输出
- **THEN** 在执行前报告 `E_EFFECT_UNPROVEN`，不得因只读取一个整数而跳过调用图。

#### Scenario: 不继承其他证明

- **WHEN** 相同的返回值或整数转换出现在要求 `@NoAlloc`、`@NoBlock`、`@Pure` 或 `@NoPanic` 的函数中
- **THEN** 该契约仍按自己的白名单拒绝；整数转换也不能用外围的隐式提升冒充获准的计算位宽。
