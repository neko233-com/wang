## MODIFIED Requirements

### Requirement: R3-lex-keywords — 关键字集合 [implemented]

词法分析器 MUST 区分大小写，且只保留下列 29 个拼写：

```
as async await break class continue else enum extern false fn for hot if
implements import in interface let new pub readonly return struct true val var wang while
```

- 依据：`crates/wang-core/src/lexer.rs`（`TokenKind` 映射与 `TokenKind::describe`）
- `val` 与 `let` 共用一个 token，均为不可变绑定。`async` 与 `await` 是两个独立 token；`await` 只在 async 上下文合法。
- `func` 与 `match` 仅由语法在特定位置识别；`go`、`self`、`nil`、`null` 都保持标识符。`self` 是方法内的隐式绑定。

#### Scenario: R3-lex-keywords 场景
- **WHEN** 解析顶层的 `hot var` 或 `enum`
- **THEN** 分别识别为热更全局声明或枚举声明，而非变量名。
- **WHEN** 解析 `let async = 1;` 或用任何其他保留拼写作局部变量名
- **THEN** 在该词的位置报预期变量名；相似大小写、前缀与后缀不视为同一词。
- **WHEN** 在普通函数中使用 `await` 表达式
- **THEN** 检查时拒绝并指出需要 `async fn`。

### Requirement: R6-decl-items — 顶层项 [implemented]

模块 MUST 区分六类顶层项：函数（含 `async fn`、`extern` 声明）、值结构／类、枚举、接口、全局及导入。其它顶层 token MUST 报以 `expected an item` 开头的错误并给出实际 token。

- 依据：`crates/wang-core/src/parser.rs`（`parse_item`）、`ast.rs`（`Item`）
- 约束：`pub` MUST 可出现在注解之前或之后，两种顺序等价。

#### Scenario: R6-decl-items 场景
- **Given** 顶层出现 `123`，**When** 检查，**Then** 诊断以 `expected an item` 开头并给出实际 token。
- **Given** `@version(\"1\") pub fn f() {}` 与 `pub @version(\"1\") fn f() {}`，**When** 检查，**Then** 两者都通过且注解都挂在 `f` 上。

### Requirement: R6a-type-names — Go 风格类型名 [implemented]

数值内建类型 MUST 使用规范拼写：`int`、`int8`、`int16`、`int32`、`int64`、`uint`、`uint8`、`uint16`、`uint32`、`uint64`、`byte`、`rune`、`float`、`float32`、`float64`。`int` / `uint` / `float` MUST 分别映射到 64 位有符号、64 位无符号、64 位浮点；`byte` MUST 映射到 `uint8`；`rune` MUST 映射到 `int32`。

#### Scenario: R6a-type-names 场景
- **Given** `let count: int = 42;` 与 `let small: byte = 255;`，**When** 运行并输出，**Then** 分别得到 `42` 与 `255`。
- **Given** `let count: i32 = 1;`，**When** 检查，**Then** 报 `unknown type \`i32\``，并提示全称 `int32`。
- **Given** `let p: *int = &count;`，**When** 检查，**Then** 报未知类型；指针仍为 `[planned]`，见 [`../../docs/language-reference.md`](../../../docs/language-reference.md) §4.4。

**R6a-type-names 约束与验证依据**

短名 `i8` / `i16` / `i32` / `i64` / `u8` / `u16` / `u32` / `u64` / `f32` / `f64` MUST NOT 是内建类型别名。词法仍将它们视为标识符。在未绑定的类型位置，检查器 MUST 报 `unknown type` 并提示规范拼写。

- 依据：`crates/wang-core/src/types.rs`（`Type::from_name`）、`checker.rs`（`resolve_type`）
- 约束：`byte` / `rune` 别名不得产生运行时包装或额外分配；解释器、AOT、Wasm 必须同行为。
- 约束：`int` 不是“平台位宽”动态类型，当前固定为 64 位，避免 AOT/Wasm 目标差异。
- 约束：`wang format` 不重写类型名拼写；类型名保持源码原样。

### Requirement: R15-coroutine-stmt — `wang func` 语句 [implemented]（基础）

`wang` MUST 引入协程语句；`func` 是可选标记，`go` 不启动协程。

- 依据：`lexer.rs` 的 `TokenKind::Wang`，`parser.rs` 的 `Stmt::Spawn`。
- 约束 1：参数限可复制标量、字符串与数组；任务内通过独立 VM 执行。
- 约束 2：主程序退出前 MUST join 所有已启动协程，避免进程提前结束。
- 约束 3：wasm 目标 MUST 使用单线程 FIFO 协作队列，不得报“不可用”或静默丢弃任务。
- 约束 4：当前无取消 / 结构化生命周期 / 抢占，属 `[partial]` 边界，见 [`../coroutines/spec.md`](../coroutines/spec.md)。

#### Scenario: R15-coroutine-stmt 场景
- **Given** `fn work() { Io.Println("x"); }`，**When** 主函数使用 `wang work();` 或 `wang func work();`，**Then** 两种写法都启动任务。
- **Given** 名为 `func` 的自由函数，**When** 写 `wang func(args);`，**Then** 直接启动该函数调用，不将它当作标记。
- **Given** `go work();`，**When** 解析，**Then** 报错，`go` 仍可单独作为普通标识符。
