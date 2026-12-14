# P01 integration migration and rollback

This note governs the isolated checked slice. It does not supersede the default compiler's active language reference. The wider [migration inventory](../../../docs/ordinary-async-migration-proposal.md) remains the basis for the final cutover.

## Accepted source in the isolated mode

```wang
async fn score(n:int32) -> int32 { return n; }
async fn consume(n:int32) {
    let child = score(n);
    let outcome = await child;
    let result:int32 = match (outcome) {
        TaskOutcome.Ready(value) => value,
        TaskOutcome.Cancelled() => -1,
        TaskOutcome.Failed() => -2
    };
    Io.Println(result);
}
fn main() {
    let job = consume(7);
    job.Join();
}
```

Here `consume(7)` queues a unit task; `job.Join()` is an explicit, synchronous status observation. `score(n)` queues one scoped int32 child. The only suspend site is `await child`, not `await child.Join()`. The negative literals are example application output, **not** status encoding. An application may also receive a negative Ready value, including the minimum int32. A channel consumer can add `out:Channel<int32>` as its second parameter and use `out.TrySend(result);` instead of printing.

## Change a caller deliberately

- If a caller needs a synchronous value, write `fn` and remove the old identity `await`; keep side-effect order, explicit blocking calls and checks. The isolated compiler rejects direct unproved async declarations instead of silently running them inline.
- If both a typed child and its observer fit this proof, use the direct calls above, inferred immutable handles, and exhaustive nominal patterns. No `Task.StartTyped`, private annotation, receipt, Snapshot or polling API. The first checked slice does not expose an unrestricted `Task<T>` type annotation or general outcome constructors.
- Keep the 27 `resumable_*.wang` and two `task_after_ms*.wang` support fixtures on their current unit-only proof. Replace each with an ordinary equivalent only after preserving its waiting graph, cancellation, scopes, cleanup, drain, capacity and worker observations. Do not delete suspension to make migration appear complete.

## Compatibility fence and rollback

1. Build the old/default and isolated typed toolchains independently. The compiler capability is global; the coordinated archive change separates default ABI 2 from typed ABI 3. Reject a mismatched, missing or unknown capability before installing a new project. Rebuild from source with the matching compiler. Do not relabel old archive bytes.
2. Do not enable this mode on main or distribute it until the source VM, newly checked cold archive and fresh Windows default PE agree on typed success, both int32 extremes, cancellation, failed arithmetic, one-shot delivery, no held worker while waiting, capacity and scope cleanup. Unsupported targets and hot replacement must decline the new execution path.
3. To abandon the experiment, keep the verified default compiler and sources. Discard the isolated integration build, not the user's working tree. If already testing a typed artifact, return to its matching default source revision and rebuild with `WANG_P01_TYPED_ASYNC` unset, including native runtime and affected archives. Restart the test process; do not migrate live tasks or reinterpret suspended frames. Roll back checker, VM, native and archive changes as a unit. Original default baseline is `588ec02`; isolated base `9ec569e` also includes the independent one-shot VM guard.
4. Delete the temporary capability only with the coordinated permanent migration, including replacement of all retained fixtures, removal of legacy synchronous await fallback and unneeded experimental launcher, tool/IR/diagnostic updates and an explicit archive compatibility decision.
