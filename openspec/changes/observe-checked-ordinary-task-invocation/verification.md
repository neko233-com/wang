# Verified on Windows

Baseline: official `6f89020c59999afab8f3120536949e1cdd2e3074` on NEKO233. Run:

```powershell
cargo test -p wang-cli --test resumable_task_parity checked_ordinary_task_invocation_keeps_source_order_and_one_arc_claim --offline
```

The regression reads the genuine checked call and source types for the two ordinary launches in `crates/wang-cli/tests/support/ordinary_task_invocation.wang`. It verifies the named synchronous target, exact ordered `int64, Arc<int64>, int64, Channel<int64>` operands, and the local identifier versus a checked Arc-returning call. It introduces no new ordinary launch type check or runtime rule.

On Windows source VM and a fresh default self-linked PE, scalar effects were emitted once in order, and the fresh Arc-producing call emitted its middle marker before worker effects. After the caller released the channel, the worker saw the expected payload and either an extra caller owner (borrowed) or no extra owner (fresh). The saved caller owner returned to its original observation after both joins. Both executions matched the same exact output, empty stderr and zero exit. The existing harness enforces a process watchdog; no elapsed-time correctness assertion or ungated in-flight count is used.

The comparison uses a fresh Arc in an ordinary synchronous parameter as its same-backend baseline. A diagnostic run observed VM raw counts 4/3 and PE 2/1 for the borrowed/fresh worker parameters: the VM keeps the evaluated ordinary argument and the parameter binding, and its receiver evaluation is also temporary. An ordinary local control therefore is not interchangeable with an ordinary parameter control. The witness checks relative owner counts, not absolute `StrongCount()` parity or a fix to method/call observation semantics.

The production normalized freestanding COFF remained unchanged (`94134eceb0a1e14886922d60153b015cc0210b167c7ab7042a2090f1df60a6f5`). Source formatting and strict OpenSpec passed. No admission denial, rollback ledger, late worker initialization, invocation or record frees, reclamation, ABI, or platform extension is demonstrated.