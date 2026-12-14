## MODIFIED Requirements

### Requirement: R1-spawn-syntax — `wang func` 语句解析 [partial]

`wang func` MUST 作为语句前缀，后接一个函数调用表达式并以 `;` 结束；解析结果为 `Stmt::Spawn { call, span }`。

- 依据：`parser.rs::parse_statement`（`TokenKind::Wang` 分支）、`ast.rs::Stmt::Spawn`
- 约束 1：缺 `;` 报 `` expected `;` after `wang func` coroutine ``。
- 约束 2：`wang func` 后不是调用表达式时，检查期报 `` `wang func` expects a function call ``（解析层先按表达式接受）。
- 约束 3：语句形态对齐 `wang func f(args)`；`wang func` 表达式本身不产生可绑定的值。

#### Scenario: R1-spawn-syntax 场景
- **Given** `fn work(id: int32) { Io.Println("worker {id} done") } fn main() { wang func work(1); }`，**When** 解析并运行（native），**Then** 独立执行 `work(1)`，主流程不等待其单步返回。
- **Given** `wang func 1 + 2;`，**When** 检查，**Then** 诊断含 `` `wang func` expects a function call ``。

### Requirement: R2-spawn-target — 可启动的目标与参数可拷贝限制 [partial]

`wang func` MUST 仅能启动 Wang 代码声明的自由函数；`extern fn`、方法、扩展方法、内置函数、闭包 MUST NOT 作为启动目标；检查器 MUST 在执行前拒绝不合法目标。参数从左到右各求值一次；VM 参数 MUST 可经 `SendValue` 拷贝。

#### Scenario: R2-spawn-target 场景
- **Given** `wang func external(1)`（`external` 为 `extern fn`），**When** 检查，**Then** 诊断含 `` `wang func` cannot spawn an `extern fn` ``。
- **Given** `wang func worker(someMap)`，`someMap` 为 Map，**When** 运行，**Then** 诊断含 `coroutine arguments must be copyable` 与 `map`。
- **Given** 字符串与整型参数 `wang func worker("a", 3)`，**When** 运行，**Then** 参数拷贝成功并进入新执行流。

#### Scenario: 标量参数保留类型
- **GIVEN** `wang func` 把 bool、float64 与最高位为 1 的 uint64 传递给任务
- **WHEN** 任务读取参数
- **THEN** VM 与 Cranelift 都保留布尔值、浮点数值及无符号数的全位宽。

**R2-spawn-target 约束与验证依据**

- 依据：`ir/call.rs` 的已检查目标计划、`interp.rs::spawn_coroutine`、`SendValue::from_value` 及 Cranelift 任务槽编码。
- 约束 1：非自由函数目标报 `` `wang func` currently supports free functions declared in Wang code ``；extern 报 `` `wang func` cannot spawn an `extern fn` ``。
- 约束 2：可拷贝参数包括 `Void/Bool/Int/UInt/Float/Str`、`Array/List`（递归拷贝元素），以及 `Channel` / `Task` / `CancellationToken` 句柄；`Map/Set/Queue/普通 Obj/Json` 传入 MUST 报 `coroutine arguments must be copyable scalars or arrays, found \`{type}\``。
- 约束 3：数组/列表参数在跨执行流前深拷贝；字符串以 `Rc<str>` 转普通 `String` 后再重建。
