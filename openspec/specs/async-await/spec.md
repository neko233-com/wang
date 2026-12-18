# async-await — `async fn` / `await` 异步模型

## Purpose

> 范围：异步函数声明、`await` 表达式、作用域规则和实验性首个 Task Join 续体；通用状态机、调度器、组合子、取消超时与跨模块热更续接仍是目标。
> 不含：并发执行流（见 [`../coroutines/spec.md`](../coroutines/spec.md)）、值与所有权模型（见 [`../ownership-memory/spec.md`](../ownership-memory/spec.md)）、热更全局保留（见 [`../hot-reload-modules/spec.md`](../hot-reload-modules/spec.md)）。
> 实现：`crates/wang-core/src/lexer.rs`、`parser.rs`、`checker.rs`、`ast.rs`、`interp.rs`；样例 `examples/Async.wang`。

## 总览

| 需求 | 主题 | 状态 |
|---|---|---|
| R1-syntax | `async fn`（含类内方法、`async fn main`）与 `await expr` 语法 | [implemented]（截至 2026-12-06 22:10 构建实测） |
| R2-sync-eval | v0.1 确定性同步求值：不切线程、不挂起 | [implemented]（截至 2026-12-06 22:10 构建实测） |
| R3-scope-rules | `await` 作用域规则与误用诊断 | [implemented] |
| R3a-async-result | 保留具名异步函数声明的结果类型，拒绝丢弃结果的启动方式 | [implemented: checker] |
| R4-state-machine-scheduler | 编译期状态机、调度器、对象池 / 零分配 | [planned] |
| R5-combinators-cancel | Future 组合子、取消与超时 | [planned] |
| R6-hot-continuation | 跨 `await` 点的模块热更续接 | [planned] |
| R7-typed-task-await | 类型化同步 Task Join | [implemented] |
| R8-resumable-task-join | 显式启动的首个 Task Join 休眠续体 | [experimental: VM + Win64 MSVC] |
| R9-bounded-second-task-join | 受限两次 Task Join 与固定保存槽 | [experimental: VM + Win64 MSVC] |
| R10-sequential-task-joins | 参数化顺序 PC 与有界保存槽 | [experimental: VM + Win64 MSVC] |
| R11-scoped-resumable-forks | 现有任务作用域、继承取消和祖先 Join | [experimental: VM + Win64 MSVC] |

> 设计参照：C# ETTask 与 Rust Future；目标是无 GC、可对象池复用、零分配的异步模型。普通入口保持确定性同步求值；R8 至 R10 仅实验性支持显式启动时的受限顺序挂起点，不能跨版本热更。

---

## Requirements

### Requirement: R1-syntax — `async fn`（含类内方法、`async fn main`）与 `await expr` 语法 [implemented]（截至 2026-12-06 22:10 构建实测）

本项 MUST 遵守以下行为与支持边界：

`async` / `await` 已进入词法关键字表；`async fn` 可声明自由函数、类内方法与入口 `async fn main`；`await expr` 作为表达式前缀参与嵌套调用。

- 依据：`lexer.rs`（`TokenKind::Async/Await`，关键字映射 `"async"`/`"await"`）、`parser.rs`（函数声明 `is_async`、类方法 `is_async`、`ExprKind::Await` 解析）、`ast.rs`（`FnDecl.is_async`、`ExprKind::Await`）
- 约束 1：`async fn` 的返回类型按普通函数返回值标注；v0.1 不包装 Future（见 R2）。
- 约束 2：嵌套 `await` 的结果可作为普通表达式参与算术与传参；语法归属对齐 [`../language-core/spec.md`](../language-core/spec.md) R11。

#### Scenario: R1-syntax 场景
- **Given** `examples\Async.wang`（类内 `async fn load`、嵌套 `await identity(id*10)`、`async fn main`），**When** 执行 `wang run examples\Async.wang`，**Then** stdout 输出 `player = Neko, score = 427` 与 `async/await ok`。
- **Given** 自由函数、类方法、入口三种 `async fn` 形态，**When** 检查期解析，**Then** 三者均识别为 async 声明，不报错。

### Requirement: R2-sync-eval — v0.1 确定性同步求值：不切线程、不挂起 [implemented]（截至 2026-12-06 22:10 构建实测）

除 R8 显式续体的受检挂起点外，普通 `await expr` MUST 立即同步求值：解释器与代码生成均把 `Await(inner)` 按普通内层表达式求值；不切换线程、不挂起执行流、不注册回调、不分配 Future 对象。

- 依据：检查器生成 `await.sync`，VM 与 Cranelift 消费同一单操作数指令，均不创建任务。
- 约束 1（强制）：v0.1 的同步 `await` MUST NOT 被描述为异步或并发原语；`await` 在此阶段不产生独立执行流。
- 约束 2：需要新执行流时使用 [`../coroutines/spec.md`](../coroutines/spec.md) 的 `wang` 语句或受支持的 Task 启动接口；普通 `await` 不启动执行流。
- 约束 3：求值结果与直接调用被 await 的函数一致；嵌套 `await` 逐层同步返回，无挂起点。

#### Scenario: R2-sync-eval 场景
- **Given** `async fn fetch_score(id: i32) -> i32 { let base = await identity(id * 10); return base + 7; }`，**When** `await fetch_score(player.id)` 同步求值，**Then** `score = 427`（42×10+7），全程在当前线程顺序执行，不新增线程。
- **Given** 普通函数调用或现有 Task 启动方式，**When** 代码中出现 `await`，**Then** 该表达式不会注册休眠帧或分配池化状态对象。

### Requirement: R3-scope-rules — `await` 作用域规则与误用诊断 [implemented]

检查期 MUST 跟踪 `async` 深度：深度为 0 的普通函数内出现 `await` MUST 报错；`await` 一个 `void` 表达式 MUST 报错。

- 依据：`checker.rs`（`async_depth`，进入 async 函数置 1；`ExprKind::Await` 分支两条诊断）
- 约束 1：普通函数内误用诊断原文固定为 `` `await` is only allowed inside an `async fn` ``。
- 约束 2：等待无返回值表达式的诊断固定为 `cannot await a `void` expression`。
- 约束 3：诊断 MUST 携带 span 与调用栈 note，格式对齐 [`../tooling-lsp/spec.md`](../tooling-lsp/spec.md) R2。

#### Scenario: R3-scope-rules 场景
- **Given** 探针文件内容：`fn f() -> i32 { return 1; }` 与普通 `fn main() { let v = await f(); }`，**When** 执行 `wang check <probe.wang>`，**Then** 诊断原文为 `error: \`await\` is only allowed inside an \`async fn\``，并定位到 `await` 的 span。
- **Given** `await` 一个返回 `void` 的函数，**When** 检查，**Then** 诊断含 `cannot await a `void` expression`。

### Requirement: R3a-async-result — Protect the declared result of a named async function

For a resolved Wang free-function call the checker SHALL distinguish a synchronous declaration from an async declaration with either a unit result or a declared value type. It SHALL use the qualified declaration before any contextual widening, without changing the order or number of call operands. This is not a new start or await operation.

#### Scenario: A result would be lost at an untyped boundary

- **WHEN** a non-void async free function is used as a function value, or a direct call to it is the target of `wang func`, `Task.Launch` or `Task.LaunchWith`
- **THEN** checking SHALL report `E_ASYNC_RESULT_ERASURE` on that reference or call, identifying the declared result type

#### Scenario: Unit and direct calls remain distinct

- **WHEN** a direct call producing `int32` is assigned to an `int64` local, a synchronous function has the same short name in another module, or a unit worker is passed to `Task.LaunchResumable`
- **THEN** the declared async result SHALL remain `int32`, the synchronous declaration SHALL NOT be treated as async, and the unit worker SHALL still require the existing continuation proof
- **AND** a value-returning worker passed to `Task.LaunchResumable` SHALL retain the existing `E_TASK_RESUME_UNPROVEN` diagnostic

### Requirement: R4-state-machine-scheduler — 编译期状态机、调度器、对象池 / 零分配 [planned]

目标契约：`async fn` SHALL 在编译期拆解为状态机（逐 `await` 点保存/恢复局部状态）；运行时提供 Future 抽象与调度器；状态对象走对象池复用，避免每任务堆分配。

#### Scenario: R4-state-machine-scheduler 场景（目标，当前不成立）
- **Given** 一个在两个 `await` 点之间持有局部变量的 async fn，**When** 第一个 await 挂起后调度器切换其它任务再恢复，**Then** 局部变量值保留；状态对象从对象池取还，不在堆上长期驻留。

**R4-state-machine-scheduler 约束与验证依据**

- 解释器与 Cranelift 对普通入口执行 `await.sync` 或 `await.task.join.sync`。R10 可顺序休眠至多八次，但任意挂起点、通用跨点局部值、专用调度器与池化仍是目标。
- 约束 1：状态机生成不得引入 tracing GC 依赖；存活状态 MUST 由 Future 句柄与调度器显式管理（见 [`../ownership-memory/spec.md`](../ownership-memory/spec.md)）。
- 约束 2：调度模型（M:N 还是线程池）与 [`../coroutines/spec.md`](../coroutines/spec.md) R6 的调度器取舍一并定稿。
- 约束 3：未来的状态机在 AOT 与解释器上 MUST 保持局部变量语义一致，按[差分验收](../parity/spec.md)验证。

### Requirement: R5-combinators-cancel — Future 组合子、取消与超时 [planned]

目标契约：SHALL 提供 Future 组合子（并发等待、任一完成、顺序串联）、任务取消与超时；取消 MUST 能在安全点生效，超时 SHALL 释放对应状态。

- 依据：MainAgent 产品需求（2026-12-06）；当前无组合子、取消令牌或超时分支
- 约束 1：组合子输入输出类型 MUST 通过 [`../type-system-generics/spec.md`](../type-system-generics/spec.md) 的容器/泛型规则表达。
- 约束 2：取消后未完成的 Future 状态 MUST 回池或随所有权释放，不留悬挂回调。

#### Scenario: R5-combinators-cancel 场景（目标，当前不成立）
- **Given** 两个 Future，**When** 目标组合子 `all` 等待两者完成，**Then** 全部完成后继续；任一超时取消时，另一任务状态被回收。

### Requirement: R6-hot-continuation — 跨 `await` 点的模块热更续接 [planned]

目标契约：异步状态 SHALL 不跨越模块版本边界：热更卸载旧模块时，挂起在 await 点的任务局部状态 MUST 被显式处置（取消、保留到安全对象或拒绝热更），不允许旧版本状态机悬挂在新模块上。

- 依据：MainAgent 产品需求（2026-12-06，"异步状态不跨越模块版本"）；当前 v0.1 无挂起点，热更规则见 [`../hot-reload-modules/spec.md`](../hot-reload-modules/spec.md) R4/R6
- 约束 1：挂起任务持有的旧模块类型引用，与模块卸载的所有权释放规则对齐（见 [`../ownership-memory/spec.md`](../ownership-memory/spec.md) R4）。
- 约束 2：热更进行中遇到挂起任务的策略（等待完成 / 取消 / 拒绝重载）在 changes 设计中定稿；未定稿前 MUST NOT 声称热更兼容 async。

#### Scenario: R6-hot-continuation 场景（目标，当前不成立）
- **Given** 一个挂起在 await 点的任务持有旧模块局部状态，**When** 触发模块热更，**Then** 该任务被按约定策略处置，不存在旧版本状态机被新模块代码继续驱动。

### Requirement: R7-typed-task-await — Synchronous Task join projection

VM and Cranelift MUST consume the same checked Task join operand when prefix await contains nominal Task.Join or its instance Await alias. The selected operand MUST be evaluated once, then delivered through the existing synchronous join/cancellation behavior. Collection and user-defined Join calls MUST retain ordinary await evaluation.

#### Scenario: Same spelling but different checked receiver
- **GIVEN** prefix awaits on Task.Join, Task.Await, a text-array Join and a class-defined Join
- **WHEN** the program is checked and executed
- **THEN** only the Task forms select the typed wait and all forms keep their existing values and call order

### Requirement: R8-resumable-task-join — Experimental bounded continuation

`Task.LaunchResumable` SHALL accept a named nongeneric async Wang worker returning void, with a checked Task join in its first local binding. R9/R10 extend the same bounded mode to other sequential top-level suspensions. Its frame SHALL have at most four proven slots (including only the awaited Task); scalar and approved handle captures SHALL be validated and owned before registration. R11 specifies how the experimental launch attaches to an existing scope.

#### Scenario: Ready result is injected into the checked continuation

- **WHEN** a newly registered frame awaits a task in the same runtime
- **THEN** a pending frame SHALL consume no worker and the terminal result SHALL schedule its checked continuation once with true for success or false for cancellation or failure without re-running Join

#### Scenario: Direct cancellation and capacity reclamation

- **WHEN** direct cancellation claims a frame before readiness
- **THEN** the body SHALL not execute and captures SHALL be released before terminal publication. Program exit SHALL drain all admitted frames and the 257th simultaneous in-flight frame SHALL fail without executing its body.

#### Scenario: Unproved code or unsupported host

- **WHEN** captures, control flow or the runtime cannot support this experiment
- **THEN** the checker or target SHALL reject the use explicitly, with no blocking fallback. The verified native target is Windows x64 MSVC; the threaded VM path does not imply support for WebAssembly or hot reload.

### Requirement: R9-bounded-second-task-join — Ordered second wait

The same experimental launch SHALL execute at most two checked awaits with distinct captured Task parameter ordinals and a straight-line middle range. Both executors SHALL persist the first Bool and at most one more typed scalar and one retained integer Arc spill across the second wait. The spill SHALL take its Arc ownership by cloning a capture. Ordinary calls, task variants and hot reload SHALL NOT change contract.

#### Scenario: Second target is still pending

- **WHEN** the first ready result executes the middle range while the second target is still gated
- **THEN** the middle SHALL execute once, release its worker, and retain a single task admission and exit ticket while the second checked Bool is not yet ready

#### Scenario: Cancellation and terminal cleanup of the second phase

- **WHEN** direct cancellation is accepted before the second-phase delivery, including during the transition from running to rearmed
- **THEN** the suffix SHALL not begin, initialized ownership SHALL release once, and task cancellation SHALL be published only after cleanup

#### Scenario: Extra control and live state is unproved

- **WHEN** an async worker would require non-straight-line middle control, a borrowed or owned unsupported spill, or an unvalidated Task operand
- **THEN** ordinary checking SHALL reject the use explicitly without blocking fallback
### Requirement: R10-sequential-task-joins — Parameterized bounded resume plan

The existing experimental launch SHALL use one frame and exit ticket with up to eight checked sequential awaits, four guarded captures and twelve initialized spills. Both consumers SHALL validate PC, target selection, result delivery and initialization before executing a phase. Only an immediate successor PC may rearm an active frame.

#### Scenario: At least three independently gated targets

- **WHEN** a worker progresses through three independently pending Task targets
- **THEN** each waiting phase SHALL release the worker, resume only from its own checked instruction, and not replay completed prior phases

#### Scenario: Bounds and terminal ownership

- **WHEN** typing requires a ninth site or thirteenth spill, or runtime delivery does not match the checked phase
- **THEN** the use SHALL be rejected without blocking fallback. The single ticket may end only after unwinding the current phase and releasing initialized frame ownership.
### Requirement: R11-scoped-resumable-forks — Shared scope accounting

Within a handled Wang task, the existing experimental launch SHALL attach to the parent's scope before publishing its handle. Descendants SHALL publish only after releasing owned frames, and the parent SHALL remain incomplete until its whole scope drains. Top-level and detached callers SHALL form new roots.

#### Scenario: Cancellation does not wait for readiness

- **WHEN** an ancestor is directly cancelled or its bound token is cancelled
- **THEN** every affected dormant continuation SHALL be unlinked for cleanup without waiting on the target, and any queued result SHALL be checked before delivery

#### Scenario: Failure, sibling and ancestor behavior

- **WHEN** a nested continuation fails, or a continuation chooses an ancestor as its typed Task target
- **THEN** the scope SHALL preserve failure precedence without cancelling siblings and the ancestor join SHALL deliver false without registering a wait

### Requirement: A checked start local prepares one continuation deadline

The Windows checked resumable deadline entry MUST allow one immutable int32 local before the producer. Its initializer MUST use only checked int32 literals, int32 captures, negation, addition, subtraction or multiplication. The local MUST be the direct duration operand, evaluated once in the start and not saved in the suspended frame. Synchronous Join and other waits MUST remain unchanged.

#### Scenario: A waiting frame yields its worker
- **WHEN** the local feeds one same-scope Task.AfterMs immediately followed by its checked await
- **THEN** the pending continuation retains no worker, and the existing terminal delivery resumes only that await once.

#### Scenario: Closing the scope while the prepared deadline is pending
- **WHEN** the owning root closes while the frame is pending on the prepared deadline
- **THEN** cleanup cancels the frame and its deadline without executing the continuation tail, using existing ownership and first-error rules.

#### Scenario: Unsupported start local
- **WHEN** the prologue would use a second binding, mutation, unsupported arithmetic or a read of the local outside its exact duration operand
- **THEN** checking rejects the resumable route before execution; no synchronous fallback is granted.

#### Scenario: A dynamic duration lies outside the existing range
- **WHEN** the evaluated duration is outside the existing Task.AfterMs bounds
- **THEN** the real deadline reports its existing Failed outcome without registering a timer; joining it through the continuation preserves the ordinary false projection and aggregate failure.
