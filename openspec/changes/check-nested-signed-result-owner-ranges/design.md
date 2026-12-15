## Decisions

1. Admit only a direct outer/inner pair of `Statement::Range` with distinct checked `LoopId` values and cursor bindings. Each exclusive range must match the two source endpoint IDs and their exact checked `int64` types. Reuse the original copied-expression proof for both endpoints. A separate unsigned proof cannot combine with this proof.
2. Require one direct immutable inner Result binding, matching the checked inner `LoopId`, the source `Result.Try` ID, and its actual operand ID. Complete the unchanged Result proof: same input/output inline layout, copied typed arguments, a private direct same-module leaf, and no escaping owner. Only publish the plan after the original complete scan succeeds, including lexical replacement identity and each applicable break/continue target.
3. Do not add an emission route. The structured emitter already evaluates each pair of endpoints at entry to its range, polls on the true header edge before that iteration's allocations, and keeps separate exit/latch and lexical cleanup marks. The existing typed cancellation fallback is distinct from the Result egress. Cleanup reads current owner variables, not the original replaced value.
4. Preserve the existing bounded contexts. A third, sibling, indirect or mixed-width range and `while` receive no new proof. No task, general owner transfer, custom lifetime, ABI, or linking change follows from this proof.

## Egress rules

| Edge | Existing cleanup unmodified by this proof |
| --- | --- |
| Inner continue, break, or body fallthrough | Leave only the inner iteration, to the inner latch or inner exit as appropriate. |
| Outer body fallthrough | Release the current row after exiting the inner loop, then advance the outer cursor. |
| Inner Result error | Release all live departing entries in reverse order and return the checked Err without entering either latch. |
| True outer header, cancellation | Leave the function before allocating the row. |
| True inner header, cancellation | Leave the function with the row live and before allocating that iteration's item. |
| False/empty range | No body-entry poll or allocation for that range; a false inner range still leaves the outer row's scope normally. |

The scope table describes existing emission from source inspection. It is not a runtime cancellation result. Weak drops also follow the existing cleanup list; they use a distinct ownership operation from strong drops.
