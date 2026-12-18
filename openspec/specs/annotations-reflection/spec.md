# annotations-reflection — 注解语法、元数据保留与 `reflect.*` 反射

## Purpose

> 范围：注解写法与值类型、可挂载目标、检查期元数据收集、运行期 `reflect` 命名空间读取。
> 不含：注解在引擎调度中的语义（规划层，见 engine-runtime）、语法位置细节（见 [`../language-core/spec.md`](../language-core/spec.md) R9）。
> 实现：`crates/wang-core/src/ast.rs`、`crates/wang-core/src/checker.rs`、`crates/wang-core/src/builtins.rs`。

## 总览

| 需求 | 主题 | 状态 |
|---|---|---|
| R1-annotation-syntax | 注解语法与四种值类型 | [implemented] |
| R2-annotation-targets | 可挂载目标与方法 public | [implemented] |
| R3-get-arg | 命名参数与位置参数回退 | [implemented] |
| R4-meta-retained | 元数据保留到运行期 | [implemented] |
| R5-reflect-api | `reflect.*` 读取 API 全表 | [implemented] |
| R6-field-reflection | 字段级注解反射 | [implemented] |
| R7-unknown-annotation | 未知注解不校验 | [partial] |
| R8-engine-convention | 引擎注解约定读取 | [planned] |

---

## Requirements

### Requirement: R1-annotation-syntax — 注解语法与四种值类型 [implemented]

注解 MUST 写作 `@name` 或 `@name(args)`；参数值 MUST 仅限四种：整数 `Int(i64)`、浮点 `Float(f64)`、字符串 `Str(String)`、布尔 `Bool(bool)`；命名参数 `k = v` 与位置参数 MUST 允许混用。

- 依据：`crates/wang-core/src/ast.rs`（`Annotation`、`AnnoArg::Pos/Named`、`AnnoValue`）
- 约束：`AnnoValue::as_string` 将四种值统一渲染为字符串：整数/浮点按数字文本、布尔为 `true`/`false`、字符串去引号；注解参数不允许表达式、标识符或容器字面量。

#### Scenario: R1-annotation-syntax 场景
- **Given** `@tag("a", 1, true, 1.5) fn f() {}`，**When** 用 `Reflect.Annotations("f")` 与位置参数读取，**Then** 依次得到 `a`、`1`、`true`、`1.5` 的字符串形式。
- **Given** 注解参数写成 `@tag(x = 1 + 2)`，**When** 解析，**Then** 不被接受为表达式参数（值类型仅四种字面量）。

### Requirement: R2-annotation-targets — 可挂载目标与方法 public [implemented]

注解 MUST 可挂在 `class`、类字段、函数、全局声明四类目标上；类方法作为 `FnDecl` 同样可挂注解。`struct` 是独立的紧凑值类型，不进入可反射的类表；不得经 `Reflect.New` 构造或经反射修改值字段。

- 依据：`crates/wang-core/src/ast.rs`（`StructDecl.annotations`、`FieldDecl.annotations`、`FnDecl.annotations`、`GlobalDecl.annotations`）、`parser.rs`（方法强制 `is_pub = true`）
- 约束：方法注解登记在 `MetaFn` 上，反射目标名形如 `Class.method`（如 `Player.buff`）；`pub` 可出现在注解之前或之后（见 language-core R6）。

#### Scenario: R2-annotation-targets 场景
- **Given** `@command("buff") fn buff(mult: i32) -> i32 { ... }` 位于 `Player` 内，**When** 运行 `examples\Class.wang`，**Then** `Reflect.Annotations("Player.buff")` 含 `command`，`Reflect.Has("Player.buff", "command")` 为 `true`。
- **Given** 字段注解 `@json(name = "player_name") name: string,`，**When** 检查，**Then** 注解挂在该字段而非类上（见 R6）。

### Requirement: R3-get-arg — 命名参数与位置参数回退 [implemented]

`Annotation::get_arg(key)` MUST 先尝试把 `key` 解析为 `usize` 索引：命中则返回第 N 个**位置**参数的字符串值；否则按命名参数名查找；都找不到返回 `None`。键 `"value"` MUST 优先匹配命名参数 `value = ...`，未命中时回退到第一个位置参数。

- 依据：`crates/wang-core/src/ast.rs`（`Annotation::get_arg`、`positional`）
- 约束：索引回退只数位置参数，命名参数不占位置序号；命名查找只匹配显式 `name = value`；读取侧 `Reflection::get` 在未命中时返回空串而非报错（见 R5）。

#### Scenario: R3-get-arg 场景
- **Given** `@system("update", order = 10)`，**When** `get_arg("0")` 返回 `"update"`，`get_arg("order")` 返回 `"10"`，**Then** 位置与命名两条路径均可读。
- **Given** `@route("/player") class Player { }`，**When** `Reflect.Get("Player", "route", "value")`，**Then** 返回 `"/player"`。
- **Given** `@component(order = 10) class Enemy { }`，**When** `Reflect.Get("Enemy", "component", "order")`，**Then** 返回 `"10"`。

### Requirement: R4-meta-retained — 元数据保留到运行期 [implemented]

检查器 MUST 把注解连同其参数收进 `Reflection` 元数据并随 `CheckedProject` 保留到运行期；注解 MUST NOT 在类型检查后被丢弃。

- 依据：`crates/wang-core/src/checker.rs`（`MetaType`、`MetaFn`、`MetaGlobal`、`MetaField`、`Reflection`，`check` 中 `reflection.types/functions/globals` 收集）
- 约束：`MetaType` 含 `name/key/annotations/fields`；`MetaFn` 含 `name/key/module/kind/owner/annotations`；`MetaGlobal` 含 `name/key/annotations`；字段注解挂在 `MetaField.annotations`。
- 约束：反射查找支持前缀 `type:` / `fn:` / `global:`；无前缀时按 type → fn → global 顺序回退匹配。

#### Scenario: R4-meta-retained 场景
- **Given** `@version("1") class Player { ... }`，**When** 程序通过 `wang run` 加载后调用 `Reflect.Annotations("Player")`，**Then** 返回数组含 `version`，证明注解从检查期保留到了运行期。

### Requirement: R5-reflect-api — `reflect.*` 读取 API 全表 [implemented]

运行期 MUST 提供以下内置函数，全部经 `reflect` 命名空间调用，不需要 import：

#### Scenario: R5-reflect-api 场景
- **Given** `@component(priority = 10) class Player { ... }`，**When** 运行 `examples\Class.wang`，**Then** `Reflect.Kind("Player")` 为 `type`，`Reflect.Get("Player", "component", "priority")` 为 `"10"`。
- **Given** 不存在的目标 `Reflect.Get("Nope", "a", "b")`，**When** 求值，**Then** 返回空串，不抛出运行期错误。

**R5-reflect-api 约束与验证依据**

| 函数 | 参数 | 返回 | 未命中行为 |
|---|---|---|---|
| `Reflect.TypeOf` | 一个运行时值 | 值类型名字符串 | 参数缺失报检查诊断 |
| `Reflect.Kind` | 目标名字符串 | `type` / `method` / `fn` / `global` / `""` | 返回空串 |
| `Reflect.Fields` | 类型名 | 字段名字符串数组 | 返回空数组 |
| `Reflect.Annotations` | 目标名 | 注解名字符串数组 | 返回空数组 |
| `Reflect.Has` | 目标名, 注解名 | `bool` | 返回 `false` |
| `Reflect.Get` | 目标名, 注解名, 参数键 | 参数字符串 | 返回空串 `""` |
| `Reflect.FieldType` | 类型名, 字段名 | 字段类型字符串 | 返回空串 |

- 依据：`crates/wang-core/src/builtins.rs`（`reflect.*` 分派）、`checker.rs`（同名检查期签名校验）、`checker.rs::Reflection`
- 约束：`Reflect.Get` 的第三个参数键遵循 R3 的索引回退规则；目标查找先匹配 `name`，再匹配全限定 `key`，再按 `key` 末段匹配；反射不提供写入或注册注解的能力。

### Requirement: R6-field-reflection — 字段级注解反射 [implemented]

MUST 提供字段级读取：`Reflect.FieldType(target, field)` 返回字段类型文本；`Reflect.FieldAnnotations(target, field)` 返回字段上注解名数组；`Reflect.FieldGet(target, field, annotation, key)` 返回字段注解参数值。

- 依据：`crates/wang-core/src/builtins.rs`（`Reflect.FieldType/field_annotations/field_get`）、`checker.rs`（`field_type_of/field_annotations/field_get`）
- 约束：字段查找限定在类型的 `MetaField` 列表内；目标不是类型或字段不存在时返回空串/空数组；字段类型文本由 `Type::to_string` 渲染。

#### Scenario: R6-field-reflection 场景
- **Given** `@json(name = "player_name") name: string,` 位于 `Player`，**When** 运行 `examples\Class.wang`，**Then** `Reflect.FieldAnnotations("Player", "name")` 含 `json`，`Reflect.FieldGet("Player", "name", "json", "name")` 为 `"player_name"`，`Reflect.FieldType("Player", "name")` 为 `string`。

### Requirement: R7-unknown-annotation — 未知注解不校验 [partial]

当前检查器 MUST NOT 对注解名做注册表校验：未识别的注解静默保留进元数据并可被反射读出，既不报错也不告警。

- 依据：`crates/wang-core/src/checker.rs`（注解仅做收集，无名称匹配/校验分支）
- 约束（残缺）：语言/引擎未定义保留注解名清单，拼写错误的注解（如 `@componenet`）不会被诊断；参数类型与数量也不按注解声明校验。行为是否升级为警告或错误，留待 changes 设计。

#### Scenario: R7-unknown-annotation 场景
- **Given** `@componenet(x = 1) class A { }`（拼写错误），**When** 执行 `wang check`，**Then** 当前通过且该注解保留；实现校验后 SHALL 对未知保留名或拼写给出诊断。

### Requirement: R8-engine-convention — 引擎注解约定读取 [planned]

目标契约：引擎侧 SHALL 以注解声明组件、系统与复制属性，例如 `@component(order = 10)`、`@system(phase = "update", order = 1)`、`@replicated(rate = 20)`，调度器通过 `reflect.*` 读取参数完成注册。

- 依据：`crates/wang-core/src/ast.rs`（注解结构已具备承载能力）；引擎对象模型为规划层，基于本 capability
- 约束：当前 `reflect` 只能读取静态元数据，不提供组件实例、系统调度或复制序列化钩子；本需求在 engine-runtime capability 落地前 MUST NOT 写成可用功能。
- 约束：约定参数名（`phase` / `order` / `rate`）的取值校验与默认值规则尚未定义。

#### Scenario: R8-engine-convention 场景（目标）
- **Given** `@system(phase = "update", order = 1) fn move() { }`，**When** 引擎启动读取 `Reflect.Get("move", "system", "phase")` 与 `Reflect.Get("move", "system", "order")`，**Then** 分别得到 `"update"` 与 `"1"` 并按序注册到对应阶段（调度行为由 engine-runtime 实现）。

### Requirement: R9-projection — 两个原生后端对齐解释器的只读元数据语义

Cranelift MUST 对 Reflect.Kind、Fields、Annotations、Has、Get、FieldType、FieldAnnotations 和 FieldGet 使用与解释器相同的目标顺序、类型/函数/全局前缀、检查器键、字段顺序及注解参数规则。支持混用字符串字面量和动态表达式。每个动态实参从左到右只求值一次，即使命中不可能；每次返回独立数组。未命中分别为空串、空数组、false。重复同名注解的读取只看第一次，枚举仍保留重复和顺序。位置键允许前导零和单个正号；命名 value 优先于首个位置值。 字符串数组直接输出或插值时使用方括号，元素之间用逗号和一个空格分隔。

#### Scenario: 未命中仍有副作用
- **WHEN** 固定为不存在的类型且字段、注解、键由带计数的函数提供
- **THEN** 三个表达式按源码顺序各执行一次，结果为空串。

#### Scenario: 方法、重复注解与数组
- **WHEN** 使用 fn:Class.method 和动态参数键 +001，或改写返回的字段数组再查询
- **THEN** 取第一个匹配注解的第二个位置值，下一次字段数组仍是原来的顺序和内容。

### Requirement: Checked reflection constructor defaults

Reflect.New MUST prove each field of the selected class has a type-correct default before constructing. A statically known class with any required initializer MUST be rejected during checking; a dynamically named VM class MUST be rejected before materialization if its default plan cannot be proved.

#### Scenario: Class with a non-defaultable field

- **WHEN** a named class has a non-null object or handle field and Reflect.New names the class
- **THEN** a literal name yields E_REFLECT_INIT_REQUIRED at the argument, and a dynamic VM name cannot materialize an object that holds void or zero in that field.

#### Scenario: Class with fully valid defaults

- **WHEN** every field has a checked default
- **THEN** VM and Cranelift construct fresh typed values for all fields and preserve the declared type and metadata identity.

### Requirement: Dynamic VM field writes use the receiver class key

For a dynamic `Reflect.FieldSet` in the VM, the receiver's checked class key MUST select the declaration. Short display names MUST NOT select mutability or field layout. An unknown class key, readonly field, or inconsistent storage for a selected declared field MUST fail before a store. A missing declaration field still returns false. This does not add dynamic field writes to the native backend or prove an erased value's type.

#### Scenario: Two modules define Cell with opposite field permissions

- **WHEN** the same runtime field name selects a writable field on one class and a readonly one on its namesake
- **THEN** the VM updates the writable receiver, rejects the readonly write and returns false for an absent member, independent of map order.

#### Scenario: A receiver cannot prove the selected slot

- **WHEN** an embedding value has an unknown class key or lacks the declared field at its expected position
- **THEN** the VM reports an error without modifying the object.
