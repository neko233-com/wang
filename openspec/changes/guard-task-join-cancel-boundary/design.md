## Decisions

The VM checks the caller before waiting and before delivering either a pending or already-ready result. It grows a native worker pool only when actually waiting. Cranelift observes the caller’s cancellation flag immediately after the existing task join call and uses generated cleanup before the synthetic return. Instance Join/Await and the existing static Task.Join follow the same path.

Synchronous await still evaluates its operand once. A live waiter sees the target's failed/cancelled result as false; this does not request ordinary caller cancellation. The single-threaded wasm would-block policy and nonblocking self/ancestor join rejection are unchanged.
