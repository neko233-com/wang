## MODIFIED Requirements

### Requirement: R7-decl-class — class / struct 与成员 [implemented]，方法体内运算 [partial]

`class` 与 `struct` MUST 解析为同一 AST 节点 `StructDecl`；类体内 MUST 支持字段（`name: Type;` 或 `readonly name: Type;`）与方法（`fn name(params) -> Ret { ... }`）。字段分隔符 MUST 只接受 `;`；字段位置写 `,` MUST 报 `field separator must be \`;\`, not \`,\``。结构体字面量 `new T { f: v, ... }` 条目之间用 `,` 分隔。

#### Scenario: 小型值结构与引用类
- **WHEN** `struct Point { x: int32; y: float32; }` 以 `new Point { x: 7, y: 2.5 }` 初始化，并经局部绑定、普通函数参数和返回值传递
- **THEN** 检查器 MUST 保留名义类型，解释器与原生后端 MUST 按字段声明顺序求值并按值复制。所有字段只读，允许 `var` 整体重新赋值；原值不受影响。`class` 的对象引用语义不变。

#### Scenario: 值结构的表示与边界
- **WHEN** 使用 `struct` 而不是 `class` 声明类型
- **THEN** AST 与检查器定义 MUST 保留 `is_value`。普通值字段支持 `int32`、`uint32`、`float32`、`uint64`、内嵌 POD 值结构和这些类型的固定数组。最多十六层，含自然对齐填充不超过 16 字节，各字段恰好初始化一次。内部四个 32 位槽位，未用槽位清零，并非外部 ABI。引用字段仅限 foundation R1 的私有局部强成员例外，不得作为内联元素。拒绝循环、泛型结构、方法、接口、字段写入、全局、普通动态容器、装箱、擦除、跨任务、入口和 FFI。值结构不参与对象反射、整值比较、打印或插值。

#### Scenario: 固定数组字段不是动态数组
- **WHEN** 值结构字段用 `[T; N]` 声明，T 为 `int32`、`uint32`、`float32`、`uint64` 或 POD 值结构
- **THEN** 只能用同样长度的数组字面量构造，用范围内的整数字面量立即索引；每个结构元素必须匹配所声明的名义类型。按实际元素步幅读取完整值；整个固定数组不得作为独立值流出字段。

#### Scenario: 无符号值字段与数组元素
- **WHEN** 用整数字面量或已有类型的表达式初始化无符号字段或元素
- **THEN** MUST 仅接受范围内的非负整数字面量或位宽不超过目标的无符号表达式。先完成源位宽运算，再零扩展；负数、有符号变量与较宽整数必须显式转换。字段和固定索引读取保留原无符号位宽。

#### Scenario: 独立局部紧密记录数组
- **WHEN** 普通同步无注解自由函数在最外层唯一一次以等长构造字面量定义 `let items: [Record; N]`，且 N 为 1–8，Record 对齐为 4 字节
- **THEN** 直接有符号下标只求值一次、先检查再按值复制，行步幅等于记录逻辑大小。整个数组不是可擦除、写入、复制或逃逸的值。

#### Scenario: R7-decl-class 场景
- **Given** `class A { n: int; fn get() -> int { return self.n; } }` 与 `let a = new A { n: 7 };`，**When** 运行 `Io.Println("v={a.get()}")`，**Then** 输出 `v=7`。
- **Given** `fn dbl(x: int) -> int { return x * 2; }` 位于 class 内，**When** 调用 `e.dbl(4)`，**Then** 输出 `8`；回归测试 `class_methods_dispatch_with_field_mutation` 覆盖。
- **Given** `class P { pub x: int; }`，**When** 检查，**Then** 报 `fields are public`，不得静默忽略 `pub`。
- **Given** `class Box<T> { value: T; fn get() -> T { return self.value; } }` 与 `let b: Box<int> = new Box { value: 42 };`，**When** 解释器与 AOT 分别运行，**Then** 都输出 `42`。
- **Given** `class P { x: int, y: int; }`，**When** 检查，**Then** 字段位置的 `,` 报 `field separator must be \`;\`, not \`,\``，且只产出成员级诊断，不级联无关错误。

**R7-decl-class 约束与验证依据**

- 依据：`crates/wang-core/src/parser.rs`（`parse_struct`）、`ast.rs`（`StructDecl { fields, methods }`）、`interp.rs`（`call_method` 注入 `self`）
- 约束 1：方法 MUST NOT 声明显式 `self` 参数；写 `fn m(self, x: int)` MUST 报 `expected \`:\` after parameter name`。
- 约束 2：方法可见性按名称首字母：大写 public，小写模块私有；跨模块调用小写方法 MUST 报 `method ... is private`。显式 `pub` 可把小写方法提升为 public，作为逃生口。
- 约束 3：`self` MUST 在方法体内可用，指向接收者。
- 约束 4：方法形参 MUST 参与算术、比较与字符串拼接；`fn dbl(x: int) -> int { return x * 2; }` 调用 MUST 返回数值。
- 约束 5：类 MAY 声明类型参数（`class Box<T>`、`class Pair<T, U>`）；类型擦除语义，解释器与 AOT 都必须可运行。泛型函数语法与检查见 [`../type-system-generics/spec.md`](../type-system-generics/spec.md) R9；约束/单态化不在本次范围。
- 约束 6：字段一律 public；字段声明前写 `pub` MUST 报 `fields are public`。字段前可写 `readonly`，初始化后不可赋值（见 type-system-generics R11）。
- 约束 7：字段声明以 `;` 结束；缺分隔符或写逗号 MUST 报成员级诊断（`expected \`;\` after field` / `field separator must be \`;\`, not \`,\``），并在成员级做错误恢复，不得级联出一串无关诊断。
