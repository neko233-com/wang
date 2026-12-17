## Why

Typed await and legacy Boolean Join have deliberately different contracts. A proved retired authored worker rejection can be handled locally; timeout, cancellation and broken custody cannot honestly be returned as a recoverable user error.

## Scope

Add `Task.JoinResult(ticket)` only to the stock Windows x64 MSVC one-shot **source VM** path, with its original root, ownership ledger and retirement terminal. No new flag or portable ABI. Do not enable it for archived or native programs, hosted/embed APIs, reopened checked projects, alternate executors, unproved helper call sites, overlapping groups, branches with live parent tickets, or other task kinds. Existing typed await and Boolean Join are unchanged.

## Fixed signed recovery carriers

The same source-only checked plan admits `Task<int32>` as `Result<int32, int32>` and `Task<int64>` as `Result<int64, int32>`. The success lane must match the original checked worker's nominal width, and the stable `Err(1)` lane remains signed Int32. The wide form uses the existing split-word inline codec: all 64 success bits are preserved independently of the tag, and the unused upper bits of the error payload are canonically clear. These are ordinary checked Result values and may pass through ordinary checked Result callees or matches. A nominal record is **not** an inline Result payload here; its existing separate task carrier and layout remain unchanged. `CancelAndJoin` stays Int32-only.

## Exact private call owner

A direct main return call or a bounded straight-line window of original immutable call bindings can borrow independently checked owner plans in private synchronous Int32 helpers. The same lowered body proof covers serial pairs, idle branches, and closed signed range turns inside a helper. A repeated activation after retirement borrows a fresh plan on the same scheduler and can read exact prior call results. Arbitrary or aliased owner calls, recursion, nested owner calls, unproved loops and observer escape remain unsupported. Ordinary value callees receive no task authority. All admitted range activations share the root turn budget; invoking a helper again never replenishes it. The original fresh source root still owns terminal retirement on normal and hard exits. A straight-line entry can interleave closed Int32 root awaits with these exact helper calls; each callee temporarily holds the original unopened suffix and hands it back only after completing its custody. Lexically closed caller branches may select helper actions through checked scalar conditions over settled receipts. Arms do not export local receipts and caller loops remain unsupported.

## Exact owned cancellation

`let cancelled: bool = Task.CancelAndJoin(ticket);` consumes the exact same-scope private `Task<int32>` ticket. The VM authorizes this observation against the original root and scheduler, atomically requests cancellation on that slot if still live, and waits for the original retired packet and removed active index. `true` means this request owns a retired cancelled outcome authenticated by an actual worker cancellation gate or by a valid completed body discarded solely at terminal cancellation; a failed or panicked body never becomes `true` even if the legacy terminal bit races to Cancelled. `false` means the worker had already successfully completed and its authentic result packet retired. The worker and caller can race normally. A pre-existing cancellation, revoked scope, timeout, failed or incoherent packet is hard, not a Boolean. Before normal process success the original stock owner still proves physical pool exit. No native/archived/host API, third-party cancellation, task alias/escape or fire-and-forget action. Legacy `Task.Cancel`, Boolean `Join`, regular await and `JoinResult` retain their behavior.

## Example

```wang
async fn worker(n: int32) -> int32 {
    Assert(false);
    return n;
}

fn main() -> int32 {
    let ticket: Task<int32> = Task.Launch(worker, 7);
    let outcome: Result<int32, int32> = Task.JoinResult(ticket);
    return match (outcome) {
        Result.Ok(value) => value,
        Result.Err(reason) => reason,
    };
}
```

The intended exit code is 1. Remove `Assert(false)` for the success example (7). The result's discriminant is meaningful: `Ok(1)` and `Err(1)` are distinct. The source VM reuses the serial observer automaton: each immutable launch and matching observation must retire before the next offer. At idle points normal checked local binds, matches and finite if/else can use the result and choose a later int32 capture. A conditional arm may acquire and observe its own ticket in the same arm, but it must enter and merge with no live observer. Only the condition actually selected by the original checked VM instruction enters the runtime plan. While a ticket is outstanding only its matching observation may execute; normal return cannot skip a later pair. Explicit lexical blocks may additionally open and close a private typed pair. Blocks can nest only between observations; each block must return normally with no pending ticket and never lend it to a sibling, child, or parent block. The existing owner reuses a single worker across the proved straight-line regions. Alternative source rows are stored independently; they never become one mandatory serial sequence. At least one checked pair must run on every admitted path, and conditional-owner exits cannot skip a later common pair. A signed half-open `for` range can re-arm a proved empty-custody turn. Bounds are evaluated once from checked local scalar expressions. All typed ranges in the root share 32 nonrenewable turns; exhausted or oversized ranges fail with the hard `E_TYPED_TASK_RANGE_BUDGET` diagnostic. A repeated body admits only finite checked local scalar and inline Result work plus its owned tasks; no hidden host calls or heap writes. `while`, jumps, result-propagation exits, and unsigned or inclusive range variants are not part of this route. A range may be empty, so an independent pair must still run on every admitted root path. No general task handle, general fallible worker ABI or deadline support is implied.
