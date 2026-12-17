## Why

Typed await and legacy Boolean Join have deliberately different contracts. A proved retired authored worker rejection can be handled locally; timeout, cancellation and broken custody cannot honestly be returned as a recoverable user error.

## Scope

Add `Task.JoinResult(ticket)` only to the stock Windows x64 MSVC one-shot **source VM** path, with its original root, ownership ledger and retirement terminal. No new flag or portable ABI. Do not enable it for archived or native programs, hosted/embed APIs, reopened checked projects, alternate executors, helpers, groups, branches with live tickets, or other task kinds. Existing typed await and Boolean Join are unchanged.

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

The intended exit code is 1. Remove `Assert(false)` for the success example (7). The result's discriminant is meaningful: `Ok(1)` and `Err(1)` are distinct. The first slice uses a single immutable literal-capture launch, a single immutable observation, and an exhaustive guard-free return matching its two directly bound payloads. No general task handle, general fallible worker ABI or deadline support is implied.
