# coroutines — `wang func` 协程模型

> 范围：`wang func f(args)` 语句的解析、调度、参数传递、隔离边界、失败传播与退出汇合。
> 不含：网络异步化（见 [`../stdlib-network/spec.md`](../stdlib-network/spec.md) R4）、词法关键字登记（见 [`../language-core/spec.md`](../language-core/spec.md) R3/R15）、值表示（见 [`../interpreter/spec.md`](../interpreter/spec.md) R2）。
> 实现：`crates/wang-core/src/parser.rs`、`crates/wang-core/src/interp.rs`（`spawn_coroutine`、`join_coroutines`）。

## 总览

| 需求 | 主题 | 状态 |
|---|---|---|
| R1-spawn-syntax | `wang func` 语句解析 | [partial] |
| R2-spawn-target | 可启动的目标与参数可拷贝限制 | [partial] |
| R3-scheduling-model | M:N 工作线程池与隔离 VM | [implemented]（运行到完成；阻塞调用占用 worker） |
| R4-panic-join | 失败传播、panic 与退出汇合 | [partial] |
| R5-wasm | wasm32 单线程协作调度 | [implemented]（FIFO，运行到完成） |
| R6-future | 通道、共享状态、取消 | [planned] |
| R7-thread-info | `thread.id` / `available_parallelism` / `yield_now` | [implemented] |

> 状态说明：`wang func` 已解析为 `Stmt::Spawn`。native 使用固定大小的工作线程池（M:N，逻辑协程数可大于 OS 线程数）；wasm32 使用单线程 FIFO 延迟任务队列。`examples/coroutine.wang`、`examples/mn.wang` 在 native 与 Node Wasm 冒烟中均实跑通过。能力残缺项逐条标 [partial]（无取消 / 结构化生命周期 / 通道 / 抢占）。

---

### R1-spawn-syntax — `wang func` 语句解析 [partial]

`wang func` MUST 作为语句前缀，后接一个函数调用表达式并以 `;` 结束；解析结果为 `Stmt::Spawn { call, span }`。

- 依据：`parser.rs::parse_statement`（`TokenKind::Wang` 分支）、`ast.rs::Stmt::Spawn`
- 约束 1：缺 `;` 报 `` expected `;` after `wang func` coroutine ``。
- 约束 2：`wang func` 后不是调用表达式时，运行期报 `` `wang func` expects a function call ``（解析层先按表达式接受，类型/目标校验在运行期完成）。
- 约束 3：语句形态对齐 `wang func f(args)`；`wang func` 表达式本身不产生可绑定的值。

#### 场景
- **Given** `fn work(id: i32) { io.println("worker {id} done") } fn main() { wang func work(1); }`，**When** 解析并运行（native），**Then** 独立执行 `work(1)`，主流程不等待其单步返回。
- **Given** `wang func 1 + 2;`，**When** 运行，**Then** 诊断含 `` `wang func` expects a function call ``。

### R2-spawn-target — 可启动的目标与参数可拷贝限制 [partial]

`wang func` MUST 仅能启动 Wang 代码声明的自由函数；`extern fn`、方法接收者、闭包当前 MUST NOT 支持；参数 MUST 可经 `SendValue` 拷贝。

- 依据：`interp.rs::spawn_coroutine`（`Res::Fn` 匹配、`is_extern` 分支）、`SendValue::from_value`
- 约束 1：非自由函数目标报 `` `wang func` currently supports free functions declared in Wang code ``；extern 报 `` `wang func` cannot spawn an `extern fn` ``。
- 约束 2：可拷贝参数仅限 `Void/Bool/Int/UInt/Float/Str` 与 `Array/List`（递归拷贝元素）；`Map/Set/Queue/Obj/Json` 传入 MUST 报 `coroutine arguments must be copyable scalars or arrays, found \`{type}\``。
- 约束 3：数组/列表参数在跨执行流前深拷贝；字符串以 `Rc<str>` 转普通 `String` 后再重建。

#### 场景
- **Given** `wang func external(1)`（`external` 为 `extern fn`），**When** 运行，**Then** 诊断含 `` `wang func` cannot spawn an `extern fn` ``。
- **Given** `wang func worker(someMap)`，`someMap` 为 Map，**When** 运行，**Then** 诊断含 `coroutine arguments must be copyable` 与 `map`。
- **Given** 字符串与整型参数 `wang func worker("a", 3)`，**When** 运行，**Then** 参数拷贝成功并进入新执行流。

### R3-scheduling-model — M:N 工作线程池与隔离 VM [implemented]

native 下 `wang func` MUST 把逻辑协程作为任务提交到当前 VM 的固定大小工作线程池（M:N）：任务数 MAY 大于 worker 数；worker 数取 `available_parallelism()`，至少为 1。每个任务 MUST 在独立 `Vm<StdHost>` 中重新装载程序；不与主 VM 共享全局表、作用域或可变状态。

- 依据：`scheduler.rs`（`Scheduler::new`、`submit`、`wait`、`worker_loop`）、`interp.rs::spawn_coroutine` / `join_coroutines`
- 约束 1：装载 `preserve_hot = false`，协程内看不到主 VM 的 `hot var` 当前值，也不写回主 VM。
- 约束 2：程序定义（函数、结构体、反射元数据）随 `project` 克隆共享；运行期值不共享。
- 约束 3（边界）：执行模型是运行到完成。`time.sleep_ms` 等阻塞宿主调用会占住 worker，直到调用返回；没有栈切换、抢占或阻塞感知扩容。它不是 Go runtime 的完整 goroutine 调度器。
- 约束 4：协程内的标准输出经各自 `StdHost` 直写 stdout，捕获到 `BufferHost` 的场景（如测试）不进入协程。
- 约束 5：不得向用户开放 `thread.create` / `thread.spawn` 一类裸线程创建 API；用户只能通过 `wang func` 创建逻辑协程。

#### 场景
- **Given** 主 VM 内修改了全局 `var`，**When** 协程函数读取同名全局，**Then** 读到的是程序初始值而非主 VM 修改后的值（隔离）。
- **Given** `examples/mn.wang` 启动 32 个 `wang func worker(i)`，**When** 在 16 核机器运行，**Then** 32 个任务全部完成，实际 `thread.id()` 去重后不超过 worker 数。
- **Given** 协程函数调用 `time.sleep_ms(1000)`，**When** 多个此类任务同时运行，**Then** 每个阻塞任务占用一个 worker（当前运行到完成模型的已知边界）。

### R4-panic-join — 失败传播、panic 与退出汇合 [partial]

主 `run` 与顶层 `run_function` 结束前 MUST 等待调度器 `pending` 归零；协程内加载失败或函数失败的诊断写入 stderr，不回传主 VM；worker 内 panic MUST 被捕获并打印固定提示，worker 继续服务后续任务。

- 依据：`scheduler.rs::wait` / `FinishGuard` / `catch_unwind`、`interp.rs::join_coroutines`
- 约束 1：协程加载失败打印 `[wang] goroutine load error: {message}`；函数执行失败打印 `[wang] goroutine \`{name}\` failed: {message}`；两者都不改变主流程返回码。
- 约束 2：worker 内 panic 打印 `[wang] a goroutine panicked`；MUST NOT 让主进程直接崩溃或让 `pending` 永久不归零。
- 约束 3（残缺）：主函数返回时 MUST 等待全部协程结束；无“主退出即强制终止协程”的规则，也无取消接口；长时间运行的协程会拖住进程退出。
- 约束 4：`wang func` 调用的返回值 MUST 丢弃，不能赋给变量或作为表达式使用。
- 约束 5：worker 内调用 `run_function` 不递归等待整个调度器，否则父任务占住 worker 等待子任务会造成池饥饿。

#### 场景
- **Given** 协程函数内 `panic("boom")`，**When** 主函数结束并汇合，**Then** stderr 含 `[wang] a coroutine panicked`，主流程不抛出该 panic。
- **Given** 协程函数返回一个 i64，**When** `wang func f()` 语句执行，**Then** 返回值被丢弃，主流程拿不到。

### R5-wasm — wasm32 单线程协作调度 [implemented]（FIFO，运行到完成）

wasm32 下 `wang func` MUST 入队延迟任务，不创建线程、不阻塞页面。队列 MUST 在 `time.sleep_ms`、`thread.yield_now()` 或程序退出时按 FIFO 排空；任务 MUST 运行到完成，不抢占。

- 依据：`interp.rs::spawn_coroutine` 的 wasm32 分支、`WebCoroutine`、`drain_coroutines`；`builtins.rs` 的 `time.sleep_ms` / `thread.yield_now` wasm32 分支
- 约束 1：`wang func` 参数限制与 native 相同，仍走 `SendValue` 可拷贝校验；方法、`extern fn` 仍拒绝。
- 约束 2：同一时刻只有一个 Wang 执行栈；`thread.id()` MUST 返回 `0`，`thread.available_parallelism()` MUST 返回 `1`。
- 约束 3：`time.sleep_ms` 不保证真实等待时长；它只提供协作让出点。CPU 密集任务必须自行分片并调用 `thread.yield_now()`。
- 约束 4：任务错误写入 stderr，主流程返回码不变；与 native 的“错误不回传主 VM”口径一致。
- 约束 5：当前是运行到完成的 FIFO，不是 goroutine 的抢占式 M:N 调度；不得在文档中声称 wasm 有并行协程。

#### 场景
- **Given** `examples/coroutine.wang`，**When** 构建为 wasm bundle 并由 Node 执行，**Then** 两个 worker 的 tick / done 与 `main end` 全部出现，顺序为入队顺序，退出码 0。
- **Given** `thread.id()` 与 `thread.available_parallelism()` 在 wasm 中调用，**Then** 返回 `0` 与 `1`。

### R6-future — 通道、共享状态、取消 [planned]

目标契约 SHALL 提供：`channel` 收发原语与 `select`、协程间安全共享可变状态、协程取消与超时、与阻塞网络调用兼容的让出点。M:N 工作线程池已由 R3 落地；R6 仅保留尚未实现的部分。

- 依据：当前源码有工作线程池与 `pending` 汇合，但无线程通道、select 或取消分支
- 约束：目标 API 形态（`chan T`、`wang func` 表达式返回句柄等）尚未在规格定稿；落地前 MUST NOT 写成可用。

#### 场景（目标，当前不成立）
- **Given** `let ch = chan i32; wang func producer(ch); let v = <-ch;`，**When** 目标运行器执行，**Then** 主流程从通道接收值（当前无通道语法与运行时）。

### R7-thread-info — 线程探测与让出 [implemented]

运行时 MUST 提供 `thread.id()`、`thread.available_parallelism()` 与 `thread.yield_now()`，native / wasm / wang2cpp AOT 三端同签名。

- 依据：`builtins.rs`（native / wasm32 分支）、`checker.rs` 命名空间与签名、`wang2cpp_runtime.hpp` 同名 builtin
- 约束 1：`thread.id()` native 返回调度器 worker id（主线程 `1`，worker 从 `2` 起）；同一 worker 上的不同协程 MAY 返回相同 id。wasm32 恒为 `0`。
- 约束 2：`thread.available_parallelism()` native 返回工作线程池大小；池未创建时取系统可用并行度，失败回退 `1`；wasm32 恒为 `1`。
- 约束 3：`thread.yield_now()` native 调用 OS yield；wasm32 排空 `wang func` 队列，是协作让出点。
- 约束 4：`build-bin` 的 Cranelift AOT 核心子集尚未覆盖 `thread.*`，遇到时构建期显式报错；完整 native 覆盖走 `build-cpp` / 解释器。`build-cpp` 的 `wang func` 也使用固定工作线程池。

#### 场景
- **Given** native `examples/thread.wang`，**When** 运行，**Then** 主线程与两个 `wang func` worker 输出不同的 `thread.id()`，且 `available_parallelism() >= 1`。
- **Given** wasm32 同一程序，**When** 运行，**Then** `thread.id()` 为 `0`、并行度为 `1`，`wang func` 任务按 FIFO 执行。
