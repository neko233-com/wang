## Why

Typed await and legacy Boolean Join have deliberately different contracts. A proved retired authored worker rejection can be handled locally; timeout, cancellation and broken custody cannot honestly be returned as a recoverable user error.

## Scope

Add `Task.JoinResult(ticket)` only to the stock Windows x64 MSVC one-shot **source VM** path, with its original root, ownership ledger and retirement terminal. No new flag or portable ABI. Do not enable it for archived or native programs, hosted/embed APIs, reopened checked projects, alternate executors, helpers, overlapping groups, branches with live parent tickets, or other task kinds. Existing typed await and Boolean Join are unchanged.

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

The intended exit code is 1. Remove `Assert(false)` for the success example (7). The result's discriminant is meaningful: `Ok(1)` and `Err(1)` are distinct. The source VM reuses the serial observer automaton: each immutable launch and matching observation must retire before the next offer. At idle points normal checked local binds, matches and finite if/else can use the result and choose a later int32 capture. A conditional arm may acquire and observe its own ticket in the same arm, but it must enter and merge with no live observer. Only the condition actually selected by the original checked VM instruction enters the runtime plan. While a ticket is outstanding only its matching observation may execute; normal return cannot skip a later pair. Explicit lexical blocks may additionally open and close a private typed pair. Blocks can nest only between observations; each block must return normally with no pending ticket and never lend it to a sibling, child, or parent block. The existing owner reuses a single worker across the proved straight-line regions. Alternative source rows are stored independently; they never become one mandatory serial sequence. At least one checked pair must run on every admitted path, and conditional-owner exits cannot skip a later common pair. Loops, jumps and result-propagation exits remain outside this checked ownership region. No general task handle, general fallible worker ABI or deadline support is implied.
