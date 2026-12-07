# coroutines — `go` 协程模型

> 范围：`go f(args)` 语句的解析、调度、参数传递、隔离边界、失败传播与退出汇合。
> 不含：网络异步化（见 [`../stdlib-network/spec.md`](../stdlib-network/spec.md) R4）、词法关键字登记（见 [`../language-core/spec.md`](../language-core/spec.md) R3/R15）、值表示（见 [`../interpreter/spec.md`](../interpreter/spec.md) R2）。
> 实现：`crates/wang-core/src/parser.rs`、`crates/wang-core/src/interp.rs`（`spawn_coroutine`、`join_coroutines`）。

## 总览

| 需求 | 主题 | 状态 |
|---|---|---|
| R1-spawn-syntax | `go` 语句解析 | [partial] |
| R2-spawn-target | 可启动的目标与参数可拷贝限制 | [partial] |
| R3-scheduling-model | 线程模型与隔离 VM | [partial] |
| R4-panic-join | 失败传播、panic 与退出汇合 | [partial] |
| R5-wasm | wasm32 目标禁用 | [implemented]（拒绝路径） |
| R6-future | 通道、共享状态、M:N 调度 | [planned] |

> 状态说明：`go` 已解析为 `Stmt::Spawn` 并有原生线程实现，`examples/coroutine.wang` 实跑通过；能力残缺项逐条标 [partial]（无取消 / 结构化生命周期 / 协程池）。`codegen.rs:580` 编译错误已不存在，当前 workspace `cargo check` 通过。

---

### R1-spawn-syntax — `go` 语句解析 [partial]

`go` MUST 作为语句前缀，后接一个函数调用表达式并以 `;` 结束；解析结果为 `Stmt::Spawn { call, span }`。

- 依据：`parser.rs::parse_statement`（`TokenKind::Go` 分支）、`ast.rs::Stmt::Spawn`
- 约束 1：缺 `;` 报 `` expected `;` after `go` coroutine ``。
- 约束 2：`go` 后不是调用表达式时，运行期报 `` `go` expects a function call ``（解析层先按表达式接受，类型/目标校验在运行期完成）。
- 约束 3：语句形态对齐 `go f(args)`；`go` 表达式本身不产生可绑定的值。

#### 场景
- **Given** `fn work(id: i32) { io.println("worker {id} done") } fn main() { go work(1); }`，**When** 解析并运行（native），**Then** 独立执行 `work(1)`，主流程不等待其单步返回。
- **Given** `go 1 + 2;`，**When** 运行，**Then** 诊断含 `` `go` expects a function call ``。

### R2-spawn-target — 可启动的目标与参数可拷贝限制 [partial]

`go` MUST 仅能启动 Wang 代码声明的自由函数；`extern fn`、方法接收者、闭包当前 MUST NOT 支持；参数 MUST 可经 `SendValue` 拷贝。

- 依据：`interp.rs::spawn_coroutine`（`Res::Fn` 匹配、`is_extern` 分支）、`SendValue::from_value`
- 约束 1：非自由函数目标报 `` `go` currently supports free functions declared in Wang code ``；extern 报 `` `go` cannot spawn an `extern fn` ``。
- 约束 2：可拷贝参数仅限 `Void/Bool/Int/UInt/Float/Str` 与 `Array/List`（递归拷贝元素）；`Map/Set/Queue/Obj/Json` 传入 MUST 报 `coroutine arguments must be copyable scalars or arrays, found \`{type}\``。
- 约束 3：数组/列表参数在跨执行流前深拷贝；字符串以 `Rc<str>` 转普通 `String` 后再重建。

#### 场景
- **Given** `go external(1)`（`external` 为 `extern fn`），**When** 运行，**Then** 诊断含 `` `go` cannot spawn an `extern fn` ``。
- **Given** `go worker(someMap)`，`someMap` 为 Map，**When** 运行，**Then** 诊断含 `coroutine arguments must be copyable` 与 `map`。
- **Given** 字符串与整型参数 `go worker("a", 3)`，**When** 运行，**Then** 参数拷贝成功并进入新执行流。

### R3-scheduling-model — 线程模型与隔离 VM [partial]

当前每个协程 MUST 启动一个独立 OS 线程（`std::thread::spawn`），线程内新建独立 `Vm<StdHost>` 并重新装载程序；不与主 VM 共享全局表、作用域或可变状态。

- 依据：`interp.rs::spawn_coroutine`（`Vm::<StdHost>::new(StdHost::new())`、`vm.load(program, false)`、`vm.run_function(...)`）
- 约束 1：装载 `preserve_hot = false`，协程内看不到主 VM 的 `hot var` 当前值，也不写回主 VM。
- 约束 2：程序定义（函数、结构体、反射元数据）随 `project` 克隆共享；运行期值不共享。
- 约束 3（残缺）：这是 1:1 OS 线程模型，不是 M:N 协程；无线程池、无协作式让出点、无通道与 select；高密度并发下线程数量等于已启动协程数。
- 约束 4：协程内的标准输出经各自 `StdHost` 直写 stdout，捕获到 `BufferHost` 的场景（如测试）不进入协程。

#### 场景
- **Given** 主 VM 内修改了全局 `var`，**When** 协程函数读取同名全局，**Then** 读到的是程序初始值而非主 VM 修改后的值（隔离）。
- **Given** 启动大量 `go` 任务，**When** 运行，**Then** 每个任务对应一个系统线程（当前模型；无线程池复用）。

### R4-panic-join — 失败传播、panic 与退出汇合 [partial]

主 `run` 与 `run_function` 结束前 MUST 汇合全部已启动协程；协程内加载失败或函数失败的诊断写入 stderr，不回传主 VM；线程 panic 被 `join` 捕获后打印固定提示。

- 依据：`interp.rs::join_coroutines`（drain + `handle.join()`）、`spawn_coroutine` 内 `eprintln!` 分支
- 约束 1：协程加载失败打印 `[wang] coroutine load error: {message}`；函数执行失败打印 `[wang] coroutine \`{name}\` failed: {message}`；两者都不改变主流程返回码（当前未复验，按源码）。
- 约束 2：线程 panic（`join` 返回 `Err`）打印 `[wang] a coroutine panicked`；MUST NOT 让主进程直接崩溃。
- 约束 3（残缺）：主函数返回时 MUST 等待全部协程结束（join）；无"主退出即强制终止协程"的规则，也无取消接口；长时间运行的协程会拖住进程退出。
- 约束 4：`go` 调用的返回值 MUST 丢弃，不能赋给变量或作为表达式使用。

#### 场景
- **Given** 协程函数内 `panic("boom")`，**When** 主函数结束并汇合，**Then** stderr 含 `[wang] a coroutine panicked`，主流程不抛出该 panic。
- **Given** 协程函数返回一个 i64，**When** `go f()` 语句执行，**Then** 返回值被丢弃，主流程拿不到。

### R5-wasm — wasm32 目标禁用 [implemented]（拒绝路径）

wasm32 构建下 `go` 启动 MUST 返回运行期诊断 `coroutines are not available in the WebAssembly runtime yet`。

- 依据：`interp.rs::spawn_coroutine` 的 `#[cfg(target_arch = "wasm32")]` 分支
- 约束：wasm 目标的并发方案见 [`../wasm-target/spec.md`](../wasm-target/spec.md)；当前 MUST NOT 在 wasm 文档中声称支持协程。

#### 场景
- **Given** wasm32 程序含 `go work()`，**When** 求值，**Then** 诊断含 `coroutines are not available in the WebAssembly runtime yet`。

### R6-future — 通道、共享状态、M:N 调度 [planned]

目标契约 SHALL 提供：`channel` 收发原语与 `select`、协程间安全共享可变状态、M:N 调度器（用户态协程 + 少量工作线程）、协程取消与超时、与阻塞网络调用兼容的让出点。

- 依据：当前源码无线程池、通道、select 或取消分支；R3 的 1:1 模型为过渡实现
- 约束：目标 API 形态（`chan T`、`go` 表达式返回句柄等）尚未在规格定稿；落地前 MUST NOT 写成可用。

#### 场景（目标，当前不成立）
- **Given** `let ch = chan i32; go producer(ch); let v = <-ch;`，**When** 目标运行器执行，**Then** 主流程从通道接收值（当前无通道语法与运行时）。
