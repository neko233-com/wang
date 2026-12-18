# coroutines — `wang func` 协程模型

## Purpose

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
| R6-channel-task-cancel | 通道、任务与协作取消 | [implemented]（native / wasm） |
| R7-thread-info | `Thread.Id` / `available_parallelism` / `yield_now` | [implemented] |

> 状态说明：`wang func` 已解析为 `Stmt::Spawn`。native 使用可增长 M:N 工作线程池（逻辑协程数可大于 OS 线程数；`Task.Join` 阻塞时可扩容）；wasm32 使用单线程 FIFO 延迟任务队列。`examples/Coroutine.wang`、`examples/Mn.wang` 在 native 与 Node Wasm 冒烟中均实跑通过。通道、任务与协作取消已落地（R6）；R11/R12 支持显式任务树；仍缺抢占、通用任务失败传播与超时。

---

## Requirements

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

### Requirement: R3-scheduling-model — M:N 工作线程池与隔离 VM [implemented]

native 下 `wang func` MUST 把逻辑协程作为任务提交到当前 VM 的 M:N 工作线程池：任务数 MAY 大于 worker 数；初始 worker 数取 `available_parallelism()`，至少为 1；协程在 `Task.Join` 阻塞时 MAY 扩容，上限 1024。每个任务 MUST 在独立 `Vm<StdHost>` 中重新装载程序；不与主 VM 共享全局表、作用域或可变状态。

#### Scenario: R3-scheduling-model 场景
- **Given** 主 VM 内修改了全局 `var`，**When** 协程函数读取同名全局，**Then** 读到的是程序初始值而非主 VM 修改后的值（隔离）。
- **Given** `examples/Mn.wang` 启动 32 个 `wang func worker(i)`，**When** 在 16 核机器运行，**Then** 32 个任务全部完成，实际 `Thread.Id()` 去重后不超过 worker 数。
- **Given** 协程函数调用 `Time.SleepMs(1000)`，**When** 多个此类任务同时运行，**Then** 每个阻塞任务占用一个 worker（当前运行到完成模型的已知边界）。

**R3-scheduling-model 约束与验证依据**

- 依据：`scheduler.rs`（`Scheduler::new`、`submit`、`wait`、`worker_loop`）、`interp.rs::spawn_coroutine` / `join_coroutines`
- 约束 1：装载 `preserve_hot = false`，协程内看不到主 VM 的 `hot var` 当前值，也不写回主 VM。
- 约束 2：程序定义（函数、结构体、反射元数据）随 `project` 克隆共享；运行期值不共享。
- 约束 3（边界）：执行模型是运行到完成。`Time.SleepMs` 等阻塞宿主调用会占住 worker，直到调用返回；没有栈切换、抢占或阻塞感知扩容。它不是 Go runtime 的完整 goroutine 调度器。
- 约束 4：协程内的标准输出经各自 `StdHost` 直写 stdout，捕获到 `BufferHost` 的场景（如测试）不进入协程。
- 约束 5：不得向用户开放 `thread.create` / `thread.spawn` 一类裸线程创建 API；用户只能通过 `wang func` 创建逻辑协程。

### Requirement: R4-panic-join — 失败传播、panic 与退出汇合 [partial]

主 `run` 与顶层 `run_function` 结束前 MUST 等待调度器 `pending` 归零；协程内加载失败或函数失败的诊断写入 stderr，不回传主 VM；worker 内 panic MUST 被捕获并打印固定提示，worker 继续服务后续任务。

#### Scenario: R4-panic-join 场景
- **Given** 协程函数内 `Panic("boom")`，**When** 主函数结束并汇合，**Then** stderr 含 `[wang] a coroutine panicked`，主流程不抛出该 panic。
- **Given** 协程函数返回一个 int64，**When** `wang func f()` 语句执行，**Then** 返回值被丢弃，主流程拿不到。

**R4-panic-join 约束与验证依据**

- 依据：`scheduler.rs::wait` / `FinishGuard` / `catch_unwind`、`interp.rs::join_coroutines`
- 约束 1：协程加载失败打印 `[wang] coroutine load error: {message}`；函数执行失败打印 `[wang] coroutine \`{name}\` failed: {message}`；两者都不改变主流程返回码。
- 约束 2：worker 内 panic 打印 `[wang] a coroutine panicked`；MUST NOT 让主进程直接崩溃或让 `pending` 永久不归零。
- 约束 3（残缺）：主函数返回时 MUST 等待全部协程结束；无“主退出即强制终止协程”的规则；可用 `Task.cancel()` 协作取消，但没有强制终止；长时间运行的协程会拖住进程退出。
- 约束 4：`wang func` 调用的返回值 MUST 丢弃，不能赋给变量或作为表达式使用。
- 约束 5：worker 内调用 `run_function` 不递归等待整个调度器，否则父任务占住 worker 等待子任务会造成池饥饿。

### Requirement: R5-wasm — wasm32 单线程协作调度 [implemented]（FIFO，运行到完成）

wasm32 下 `wang func` MUST 入队延迟任务，不创建线程、不阻塞页面。队列 MUST 在 `Time.SleepMs`、`Thread.YieldNow()` 或程序退出时按 FIFO 排空；任务 MUST 运行到完成，不抢占。

#### Scenario: R5-wasm 场景
- **Given** `examples/Coroutine.wang`，**When** 构建为 wasm bundle 并由 Node 执行，**Then** 两个 worker 的 tick / done 与 `main end` 全部出现，顺序为入队顺序，退出码 0。
- **Given** `Thread.Id()` 与 `Thread.AvailableParallelism()` 在 wasm 中调用，**Then** 返回 `0` 与 `1`。

**R5-wasm 约束与验证依据**

- 依据：`interp.rs::spawn_coroutine` 的 wasm32 分支、`WebCoroutine`、`drain_coroutines`；`builtins.rs` 的 `Time.SleepMs` / `Thread.YieldNow` wasm32 分支
- 约束 1：`wang func` 参数限制与 native 相同，仍走 `SendValue` 可拷贝校验；方法、`extern fn` 仍拒绝。
- 约束 2：同一时刻只有一个 Wang 执行栈；`Thread.Id()` MUST 返回 `0`，`Thread.AvailableParallelism()` MUST 返回 `1`。
- 约束 3：`Time.SleepMs` 不保证真实等待时长；它只提供协作让出点。CPU 密集任务必须自行分片并调用 `Thread.YieldNow()`。
- 约束 4：任务错误写入 stderr，主流程返回码不变；与 native 的“错误不回传主 VM”口径一致。
- 约束 5：当前是运行到完成的 FIFO，不是 goroutine 的抢占式 M:N 调度；不得在文档中声称 wasm 有并行协程。

### Requirement: R6-channel-task-cancel — 通道、任务与协作取消 [implemented]

运行时 MUST 提供语言内置的 `Channel<T>`、`Task` 与 `CancellationToken`：Kotlin 风格工厂 + 方法，不暴露裸线程或裸队列。通道 MUST 支持有界容量、阻塞/非阻塞收发、关闭与 `select` 就绪查询；任务 MUST 支持取消与 join；取消 MUST 是协作式的，并在语句、循环与阻塞通道操作处检查。

#### Scenario: R6-channel-task-cancel 场景
- **Given** `fn worker(ch: Channel<int>) { ch.send(41); }` 与 `let t = Task.Launch(worker, ch);`，**When** 主流程 `ch.receive()`，**Then** 得到 `41`，`t.join()` 为 `true`。
- **Given** `let token = Cancel.Token(); let t = Task.LaunchWith(token, spin, token); token.cancel();`，**When** `t.join()`，**Then** 返回 `false`，`t.isCancelled()` 为 `true`。
- **Given** wasm32 下同一程序，**When** `receive()` 无数据且协作队列已排空，**Then** 报 “would block”，主流程不会冻结。

**R6-channel-task-cancel 约束与验证依据**

- 依据：`builtins.rs`（`ChannelState`、`channel_table`、`TaskSlot`、`task_table`、`token_table`、`call_channel_method`、`call_task_method`、`call_token_method`）；`interp.rs`（`SendValue::Handle`、`Vm::launch_task`、`set_cancel_flag`、`check_cancelled`）；`scheduler.rs`（`submit_task`、`TaskFinishGuard`）
- 约束 1：API 为 `Channel.Create/buffered/unlimited/rendezvous/select`，`send/sendBlocking/trySend/receive/tryReceive/receiveOr/close/isClosed/len/capacity`，`Task.Launch/launch_with/cancel/join/isDone/isCompleted/isCancelled`，`Cancel.Token/cancel/isCancelled/throwIfCancelled`。
- 约束 2：`Channel` / `Task` / `CancellationToken` 以 `Obj` 句柄 + 进程级 registry 表示；跨协程传递时只传数字 id，`SendValue::Handle` MUST 保留 `Channel`、`Task`、`CancellationToken` 三类句柄。
- 约束 3：`capacity == 0` 当前按 1 处理，不是严格 rendezvous；`Channel.Unlimited()` 容量为 1,000,000；`Channel.Select` 只返回就绪下标，不消费值。
- 约束 4：取消 MUST 设置共享 `AtomicBool`；worker VM 在每条语句、`while`/`for` 循环与阻塞 `send`/`receive` 处检查，命中后返回 `coroutine cancelled`。已取消任务 MUST NOT 打印失败日志。
- 约束 5：native `Task.Join` 使用 `Condvar` 等待；wasm32 `Task.Join` 先 `drain_coroutines()`，仍不能完成时报 “would block”，不得卡死浏览器。
- 约束 6（边界）：通道 registry 不回收；普通 class / Map / Set 负载不能跨协程传递；匿名闭包不能作为 `Task.Launch` 目标；不支持的原生用法应显式报错。

### Requirement: R7-thread-info — 线程探测与让出 [implemented]

运行时 MUST 提供 `Thread.Id()`、`Thread.AvailableParallelism()` 与 `Thread.YieldNow()`，VM 与 wasm 同签名，原生支持范围见下。

#### Scenario: R7-thread-info 场景
- **Given** native `examples/Thread.wang`，**When** 运行，**Then** 主线程与两个 `wang func` worker 输出不同的 `Thread.Id()`，且 `available_parallelism() >= 1`。
- **Given** wasm32 同一程序，**When** 运行，**Then** `Thread.Id()` 为 `0`、并行度为 `1`，`wang func` 任务按 FIFO 执行。

**R7-thread-info 约束与验证依据**

- 依据：`builtins.rs`（native / wasm32 分支）、`checker.rs` 命名空间与签名、`wang-aot/src/runtime.c` 的 `wang_thread_id`
- 约束 1：`Thread.Id()` native 返回调度器 worker id（主线程 `1`，worker 从 `2` 起）；同一 worker 上的不同协程 MAY 返回相同 id。wasm32 恒为 `0`。
- 约束 2：`Thread.AvailableParallelism()` native 返回工作线程池大小；池未创建时取系统可用并行度，失败回退 `1`；wasm32 恒为 `1`。
- 约束 3：`Thread.YieldNow()` native 调用 OS yield；wasm32 排空 `wang func` 队列，是协作让出点。
- 约束 4：Cranelift `Thread.Id` 主线程为 1，其他工作线程从 2 开始，托管线程池按工作线程复用标识；其余未实现的 `Thread` 操作显式拒绝。

### Requirement: R8-try-send — 非阻塞尝试发送
解释器、Cranelift native 和自举编译器 MUST 在同一互斥区检查容量并在成功时将值准确入队一次。满或已关闭时立即返回 false，不等待消费者，不丢弃队首或写入被拒的值。

#### Scenario: 容量一
- **WHEN** 空通道连续尝试发送 41 和 42，取出后尝试发送 43 再关闭
- **THEN** 前两次依次返回 true、false，取出 41；关闭后仍可取出 43，再尝试发送返回 false。

### Requirement: R10-task-terminal-state — Stable task cancellation and result

Task completion MUST record the cancellation result once. A late request or late shared-token cancellation MUST NOT change a terminal Task result. Task.Cancel MUST request cancellation of only the running handle, and return false if it has already finished or already has a cancellation request. CancellationToken.Cancel MAY still request cancellation of every bound running task. Task.IsCompleted MUST be false for a terminal cancelled task.

#### Scenario: Late request does not rewrite success
- **GIVEN** a task has joined successfully
- **WHEN** its handle and its shared token are cancelled
- **THEN** Task.Cancel returns false and all later Join and status calls report the original success

#### Scenario: A task cancellation does not cancel its peers
- **GIVEN** two running tasks use the same token
- **WHEN** one handle is cancelled twice
- **THEN** the first request is accepted, the second is rejected, and its token and peer are not cancelled

### Requirement: R11-scoped-task-trees — Explicit structured task completion

`Task.LaunchScoped` MUST attach the new task to its caller if the caller has a task handle, and start a root otherwise. The worker MUST be a named synchronous non-generic Wang function returning `void` with matching arguments (at most four). Existing launch APIs MUST remain unlinked. A linked parent MUST NOT become terminal before its body and all linked descendants are terminal.

#### Scenario: Descendants outlive their immediate callers
- **GIVEN** a root body starts a linked child that starts a linked grandchild
- **WHEN** the root and child bodies return while the grandchild is blocked
- **THEN** the root remains non-terminal until the grandchild completes and its effects are visible after a successful Join

### Requirement: R12-scoped-task-cancellation — Tree cancellation and cyclic join

A live ancestor's cancellation request MUST reach descendants at cooperative checkpoints. A cancelled descendant MUST make the ancestor's terminal `Join` and `IsCompleted` false without requesting cancellation of remaining siblings. A task joining itself or a linked ancestor MUST get false without waiting or changing the target state.

#### Scenario: Scoped cancellation does not spread sideways
- **GIVEN** two linked sibling tasks under one root
- **WHEN** one sibling is cancelled while the other completes
- **THEN** the root joins unsuccessfully but the other sibling completes normally

#### Scenario: Join within the target's own tree
- **GIVEN** a linked child holds its ancestor's handle
- **WHEN** the child joins the ancestor
- **THEN** the call immediately returns false without cancelling the child or ancestor

### Requirement: R13-fallible-task-panic — Checked Panic in a scoped worker

`Task.LaunchFallible` MUST link like `LaunchScoped` and reject unproven synchronous return paths at check time. An explicit Wang `Panic` in that worker MUST report one diagnostic, stop evaluating the worker and execute its supported cleanup; it MUST NOT terminate the process. Terminal failure MUST roll up without cancelling siblings. `IsFailed` MUST distinguish failure from cancellation, and failed `Join` MUST return false.

#### Scenario: A Panic in the first operand through recursion
- **GIVEN** a fallible scoped task calls a recursive helper as the first operand of a call
- **WHEN** an inner helper executes Panic
- **THEN** subsequent operands and all worker continuations are skipped, and the joiner observes failure without losing the process

#### Scenario: Closure includes a foreign or callback edge
- **GIVEN** a proposed worker can invoke a return path outside verified direct Wang frames
- **WHEN** normal checking resolves Task.LaunchFallible
- **THEN** checking rejects the unproven path before either backend can execute it

### Requirement: R14-task-join-cancel-delivery — Cooperative join return boundary

Task Join, its instance Await alias, and static Task.Join MUST observe cancellation of the caller before delivering a result, including for an already-terminal target. A live caller joining a failed or cancelled target MUST receive false and continue normally. Synchronous await of a Join call MUST preserve this boundary, without introducing a suspension or wakeup ABI.

#### Scenario: Cancellation before task result delivery
- **GIVEN** an expression cancels its own worker before evaluating Join as a later operand
- **WHEN** Join waits or reads an already available result
- **THEN** the cancelled worker runs supported cleanup without consuming the result or evaluating later expressions

### Requirement: R15-fallible-numeric-traps — Checked numeric traps in a scoped worker

A checked `Task.LaunchFallible` worker MUST handle integer div/rem by zero and ordered NaN comparisons through its scoped failure path. The typed trap MUST be recorded once after both operands run once in order. The worker MUST skip subsequent evaluation, run supported cleanup and finish as failed, not cancelled. Other invocations MUST retain ordinary failures.

#### Scenario: Nested checked helper fails during argument evaluation
- **WHEN** a checked integer helper traps during the first argument of another call in a fallible worker
- **THEN** the helper and worker return through supported cleanup without evaluating the next argument, and the joiner and ancestor can observe terminal failure without exiting the process.

#### Scenario: Checked helper called synchronously outside an opt-in worker
- **WHEN** main or a legacy worker directly calls the same reachable helper and the numeric guard traps
- **THEN** it is not recovered as a scoped failure and follows the unchanged ordinary backend failure path.

### Requirement: R16-fallible-index-traps — Checked reads in a scoped worker

A running checked `Task.LaunchFallible` worker MUST recover out-of-bounds typed index reads through its scoped failure path after evaluating the receiver, then the index, once each. The extent MUST belong to the actual storage or view window. Ordinary calls MUST retain their ordinary getter and failure behavior.

#### Scenario: Negative index, exact extent, and empty storage
- **WHEN** a typed array, list, bytes or view read falls outside its extent
- **THEN** the active fallible task emits one bounds diagnostic, skips the continuation and finishes as failed after supported cleanup.

#### Scenario: View with nonzero base offset
- **WHEN** the first byte of a checked nonzero-offset view is read in a fallible worker
- **THEN** the read succeeds at view index zero and index equal to the view length fails even if the parent buffer is larger.

### Requirement: R16 Checked statements in scoped failure proof

Legacy `Task.LaunchFallible` MUST prove calls and writes from the checked executable statement prefix. Source typing and launch-site validation MUST still cover complete source. Resumable proof MUST visit complete checked bodies, preserve its approved-await policy and reject prohibited Global and Index write places even when the target is not an evaluated operand.

#### Scenario: A legacy helper has work after a structural transfer
- **WHEN** the only otherwise unsupported operation appears after a direct return, break, continue or definitively transferring lexical scope
- **THEN** it does not block legacy Fallible proof; operands on the live transfer and potentially taken branches are still checked.

#### Scenario: A prohibited write remains in a resumable body
- **WHEN** a resumable root or helper writes a global or indexed target, including after a return
- **THEN** that source-shaped proof rejects the write even if no standalone target expression would be evaluated.

### Requirement: Checked scoped assertion exits

A checked `Task.LaunchFallible` worker MUST evaluate `Assert`, `AssertEq`, and `AssertNe` operands once, left to right. The VM and Cranelift MUST report the first failure once and take the existing scoped failure edge with supported cleanup.

#### Scenario: Checked assertion failure

- **WHEN** a checked opted-in task or its synchronous helper observes a failed assertion
- **THEN** the failed assertion stops later execution, cleans up, makes Join return false with IsFailed true, and leaves the parent and siblings running.

#### Scenario: Operand failure first

- **WHEN** the left assertion operand encounters its own checked failure
- **THEN** only that failure is reported; neither the right operand nor the assertion's failure is executed.

#### Scenario: Unsupported resumable assertion

- **WHEN** a resumable tail or its helper contains an assertion
- **THEN** closure validation still rejects the unproven resumable path.

#### Scenario: Ordinary assertion

- **WHEN** an assertion fails outside an opted-in task or inside an ordinary native test
- **THEN** ordinary failure and native test reporting are unchanged.

### Requirement: Invariant channel payload identity across erasure

Checking MUST reject restoring a typed Channel from an erased value, with diagnostic `E_CHANNEL_ERASURE`. A compatible structural view or ownership conversion MUST NOT recover the erased channel payload identity indirectly. Same typed aliases and one-way erasure remain valid.

#### Scenario: Erased cast

- **WHEN** an erased expression is cast to a channel or a structural type containing a channel
- **THEN** checking fails at the cast operand before execution or creating a package.

#### Scenario: Erased generic or wrapper

- **WHEN** implicit conversion from an unresolved generic value or a compatible erased wrapper would restore a typed channel payload
- **THEN** checking fails at the conversion operand.

#### Scenario: Valid typed transport

- **WHEN** an existing channel is passed as exactly the same typed Channel, including a nominal element type, or is erased to `any` without recovery
- **THEN** the channel is not copied or retagged, and existing typed aliases keep their behavior.

### Requirement: Owned VM channel delivery during root close

On Windows x64 MSVC, an authenticated ordinary VM worker MUST order each ready blocking channel dequeue or enqueue against its owning root's close. A ready enqueue that needs backing MUST observe its own close before preparing one spare slot outside the ledger gate. The final transfer MUST not allocate under the gate. Close winning MUST leave logical contents unchanged; an already committed transfer MUST not be undone.

#### Scenario: Close wins before the waiting operation can commit
- **WHEN** the root has published close, then an independent peer makes a slot or value available to the waiting worker
- **THEN** the canceled worker neither appends nor removes a value and does not close or notify the channel on behalf of that operation
- **AND** the independent peer still observes its normal FIFO behavior

#### Scenario: The transfer commits before close
- **WHEN** an eligible ordinary worker finishes the transfer before its ledger closes
- **THEN** the queue keeps that transfer exactly once; a later close does not revoke it

#### Scenario: A blocking enqueue would grow the backing deque
- **WHEN** the slot is open and logically ready but actual backing has no spare item, and owning close was not observed
- **THEN** the worker requests room for one additional item using ordinary deque growth before taking the ledger gate
- **AND** if close wins before the push it returns the existing cancellation error without publishing a value; backing grown during the race need not be undone and does not change logical capacity

#### Scenario: The channel is already closed or the worker is outside the route
- **WHEN** the channel slot was already closed when inspected for the send, or the caller is outside the exact ordinary-worker route
- **THEN** the closed slot reports the existing channel-closed error, and other callers keep their existing operation and allocation path
