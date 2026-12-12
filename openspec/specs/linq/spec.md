# linq — 集合查询方法

## Purpose

> 范围：`Array` / `List` 上的 `where` / `map` / `any` / `all` / `count` / `first`，以及作为参数的命名函数引用。
> 不含：匿名 lambda / 闭包 / 捕获变量 / `group_by` / `join` / 延迟查询对象。

## 总览

| 需求 | 主题 | 状态 |
|---|---|---|
| R1-function-ref | 命名函数引用 | [implemented]（无捕获） |
| R2-query-methods | 集合查询方法 | [implemented] |
| R3-type-check | 谓词与映射签名校验 | [implemented] |
| R4-backends | 解释器 / wasm / wang2cpp | [implemented] |
| R5-lambda | 匿名 lambda / 闭包 | [planned] |

## Requirements

### Requirement: R1-function-ref — 命名函数引用 [implemented]

本项 MUST 遵守以下行为与支持边界：

模块级自由函数名 MAY 作为表达式产生函数引用；其类型为 `fn(params) -> ret`。当前函数引用不可捕获局部变量，不可指向方法或 `extern fn` 以外的动态值。

- 依据：`Type::Fn`、`Value::Fn`、`Res::FnRef`、`checker.rs` 的 `Ident` 分支、`interp.rs` 的 `Ident` 分支。
- 约束：函数引用只用于把函数作为参数传递；`let f = is_even;` 可构造，但当前调用 `f(x)` 不是通用能力。
- 约束：`wang func` 的参数仍走 `SendValue`，函数引用不是可拷贝协程参数。

#### Scenario: 以自由函数名作为表达式

- **WHEN** 以自由函数名作为表达式
- **THEN** 得到相应签名的函数引用。

### Requirement: R2-query-methods — 集合查询方法 [implemented]

`Array<T>` / `List<T>` MUST 提供：

#### Scenario: 对集合使用 where

- **WHEN** 对集合使用 where
- **THEN** 只保留满足谓词的元素。

**R2-query-methods 约束与验证依据**

| 方法 | 签名 | 返回 |
|---|---|---|
| `where` | `fn(T) -> bool` | 同容器 `T` |
| `map` | `fn(T) -> R` | 同容器 `R` |
| `any` | `fn(T) -> bool` | `bool` |
| `all` | `fn(T) -> bool` | `bool` |
| `count` | 无可选谓词 / `fn(T) -> bool` | `int` |
| `first` | 无可选谓词 / `fn(T) -> bool` | `T` |

- 依据：`checker.rs::check_linq_method`、`builtins.rs::call_list_method`、`codegen.rs::linq_call`、`wang2cpp_runtime.hpp` 的 `w_method`。
- 约束：`where` / `map` 保持容器种类：数组进数组出，List 进 List 出。
- 约束：`first` 在空集合或无匹配时 MUST 报错，不返回零值。
- 约束：`count()` 无参返回长度；`count(pred)` 返回匹配数。
- 约束：查询按顺序遍历；不修改原集合。

### Requirement: R3-type-check — 谓词与映射签名校验 [implemented]

- `where` / `any` / `all` / `count(pred)` / `first(pred)` 的参数 MUST 是 `fn(T) -> bool`，允许 `T` 到谓词首参的宽化（例如 `int32` 元素传给 `fn(int64)`）。
- `map` 的参数 MUST 是单参数函数；返回类型取函数返回类型。
- 非函数实参 MUST 报 `expects a predicate` / `expects a function`。

#### Scenario: where 的谓词不返回 bool

- **WHEN** where 的谓词不返回 bool
- **THEN** 检查期拒绝调用。

### Requirement: R4-backends — 解释器 / wasm / wang2cpp [implemented]

本项 MUST 遵守以下行为与支持边界：

- 解释器：`Value::Fn` + `Vm::call_function` 逐元素调用。
- wasm：同解释器，单线程 FIFO 上下文内执行。
- wang2cpp：谓词必须是**命名模块函数**；代码生成期内联为循环，不构造通用函数值。
- `build-bin`（Cranelift）当前不支持 `List` 与函数值，LINQ 不可用；不得回退到 VM 并声称 AOT 成功。

#### Scenario: 解释器执行 where

- **WHEN** 解释器执行 where
- **THEN** 按元素调用谓词。

### Requirement: R5-lambda — 匿名 lambda / 闭包 [planned]

目标语法（未定稿）SHALL 支持 `xs.where(x => x > 0)` 或 `xs.where(|x| x > 0)`，并允许捕获外层局部变量。落地前：

- MUST NOT 在文档/站点写“支持 lambda”。
- 现有 `where(is_even)` 是命名函数引用，不是 lambda。

#### Scenario: R5-lambda 场景
- **Given** `fn is_even(n: int) -> bool`，**When** `xs.where(is_even)`，**Then** 返回偶数子集。
- **Given** `fn square(n: int) -> int`，**When** `xs.map(square)`，**Then** 返回平方集合。
- **Given** `xs.where(1)`，**When** 编译，**Then** 报 `expects a predicate`。
