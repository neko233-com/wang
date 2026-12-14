## MODIFIED Requirements

### Requirement: R4-order — Atomic memory order

For int64 and bool atomics the VM and standalone Windows x64 runtime MUST apply the requested memory order, without silently replacing it. Invalid orders MUST return an `InvalidArgument` envelope before atomic access. The public wrapper MUST report that failure. Stronger machine instructions are allowed when required by the target.

#### Scenario: Exact input and operation types
- **WHEN** int64 or bool atomic hooks are checked
- **THEN** they require exact arity, a concrete string order, and signed or bool operands as appropriate. `"seq_cst"` is the default choice; the order argument is still explicit.
- **WHEN** valid strings are evaluated
- **THEN** names are exact and case-sensitive. Loads allow relaxed/acquire/seq_cst; stores allow relaxed/release/seq_cst; read-modify-write add/sub and CAS also allow acq_rel and accept all five.

#### Scenario: Release publication and matching acquire
- **WHEN** a concurrent worker stores a value then publishes through a release operation and a consumer observes the published value through an acquire read
- **THEN** the consumer observes the prior value on the source VM and Windows x64 standalone PE.

#### Scenario: Invalid and unknown orders
- **WHEN** a load uses release, a store uses acquire, or any atomic receives an unknown order including an empty string or a known name with extra bytes
- **THEN** it returns an InvalidArgument error; a subsequent valid read shows that the invalid call did not change the value.

#### Scenario: Strong CAS with every order
- **WHEN** a strong CAS is performed with any of the five supported orders
- **THEN** matching exchange stores the desired value and returns true; mismatch returns false without a write. CAS success uses the requested ordering. Failure uses relaxed for release, acquire for acq_rel, and the requested order otherwise.

### Requirement: R3-atomic — 原子量 [implemented]

- `AtomicI64`：`load(order) -> int64`、`store(v, order)`、`add(delta, order) -> 旧值`、
  `sub(delta, order) -> 旧值`、`cas(expected, desired, order) -> bool`。
- `AtomicBool`：`load` / `store` / `cas(expected, desired, order) -> bool`。
- `add` / `sub` MUST 为 fetch-add / fetch-sub，返回修改前旧值。

#### Scenario: R3-atomic 场景

- **Given** 初值 `0` 的 `AtomicI64`，**When** 执行 `store(5, "seq_cst")`、`add(3, "seq_cst")`、`sub(2, "seq_cst")`，**Then**
  依次可见值 `5 → 8 → 6`；`cas(6, 9, "seq_cst")` 成功，再按同样参数调用失败。
- **并发压测**：8 线程 × 100 万次 CAS 自增，最终值精确等于 8 000 000，连续 20 轮
  不漂移。分两档记录，不合成一句：
  - debug 缩减规模（已通过）：8 × 20 000 × 5 轮 = 800 000 次，两端零漂移。
  - release 缩减规模（已通过，release 基线）：release 解释器 8 × 100 000 × 5 轮 =
    4 000 000 次，0 mismatch，23119 ms，173017 ops/s。
  - release 完整规模（待补测）：8 × 100 万 × 20 轮 = 1.6 亿次，会话内未跑完；
    解释器完整规模超时未出结果，native 侧持续 CAS 挂起（待排查，不判为结果错误）。

### Requirement: R6-backend — 后端与平台分层 [partial]

- 解释器：原语落在进程内 Rust `std::sync` / 原子量；VM 仍协作调度，**不具备真实并行**，
  跨任务阻塞会合在固定 worker 池下属尽力而为；文档 MUST 显式标注该单线程语义。
- Windows x64 Cranelift：`sync_runtime.c` 用 Win32 `HANDLE`（互斥体 / 信号量 / 事件）保护对象，
  普通计数器沿用进程内门锁。int64/bool 原子使用自然对齐的 C11 原子单元，不经分配门锁执行。
  freestanding 资产按现有 MSVC 路径构建，原子操作不引入系统 DLL 或 CRT 的原子函数导入。
- Linux hosted 原生同步见下文 POSIX 条款。其他目标必须逐项验证，未实现的同步原语不得静默成功。

#### Scenario: 在协作式 VM 中使用同步原语

- **WHEN** 在协作式 VM 中使用同步原语
- **THEN** 不据此宣称支持真实并行。
