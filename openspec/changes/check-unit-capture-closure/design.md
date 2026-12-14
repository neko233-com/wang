## Decisions

One captured Task, one root PC, one outgoing Stop, no spills. The checked target mask remains `1 << 16`. Slots: **0** Task; **1** Channel<int> / Channel<int32> / Arc<int>; **2** optional Scalar or Arc<int>; **3** optional Scalar. Local handles and pure scalar literals are evaluated before retaining. No other dependency or computed capture. Win64 must check the matching private frame shape including initialized and unused slots before admission.

An inferred immutable binding starts the observer. A stand-alone observer call is permitted only from ordinary main, which already owns root drain. The expression still has its checked start identity; discarding the handle does not detach the frame or erase a non-Unit result. This does not grant nested, transmitted or arbitrary asynchronous starts.

The second instruction must match the first binding's delivery directly. Authenticate its expression ID, subject ID, await ID, descriptor family, module and all three payload-free unguarded cases. The failure walker skips **only** these three pattern spellings: they are not executable calls. It checks the subject, arm results, remaining statements, both branch paths and synchronous helpers, carrying the nested-launch prohibition transitively. A helper such as `division` belongs to the recoverable return graph, so the caller still cleans its cloned Arc on failure.

## Fixture matrix

Names below use `crates/wang-core/tests/support/typed_unit_<name>.wang.txt`. They are source inputs, not standalone installed examples.

| Input | Worker → slots after Task | Starts | Required live evidence |
|---|---|---:|---|
| race | waiter → channel, owner | 1 | Retain previous 100-round ready/cancel assertions and baseline counts. |
| workers | dormant → owner | 1 | Park 128 frames, measure worker occupancy between both external gates, cancel and recover the full baseline without a tail print. |
| limit_drain | dropped_handle → owner, int | 3 | Admit 256, reject excess without an extra retain, reclaim, then print main-return followed by 42 from the unobserved final frame. |
| join | waiter → channel, owner, int; static_waiter → channel; alias_waiter → channel, owner, int; scalar_waiter → channel, float32, bool | 8 | Prove pending/ready/chain, cancellation vs failure, the divide-by-zero cleanup edge and scalar transport. |

## Boundaries and rollback

This does not prove additional suspension sites, parent launches, cycles or generalized payloads. Group A needs source VM, cold archive and default self-linked Win64 checks before sign-off. Keep both configurations isolated. On failure stop new launches, drain and return to the complete preceding compiler, runtime, matching archives and source controls.
