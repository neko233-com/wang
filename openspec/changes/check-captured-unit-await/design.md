## Context

This is the race case of migration group A, not the entire group. The experiment keeps the same compiler boundary and existing Unit handle. No additional start API or persistent frame representation is introduced.

## Decisions

- Infer the terminal family from the checked lexical source. An async Task parameter carries Unit; an immediate typed child binding carries its declared result. An alias or shadow does not inherit this proof.
- In main, `let suspended = waiter(target, out, shared);` uses existing local captures only. The Unit wait is PC1 at instruction 0, slot 0, then Stop; no spills, deadline, newly produced child or replay. The shared verifier checks the operation, worker plan, slot types, operand and await IDs against the checked body.
- `TaskOutcome.Ready()`, `Cancelled()` and `Failed()` have no payload for Unit. They do not share nominal identity with int32. A match selects either a bool guarding exactly one `Channel<int>.TrySend(shared.Get())` or an int32 literal sent to the captured status channel. No hidden blocking Join or fallthrough to ordinary evaluation.
- The waiter owns the retained capture only while active. Target cancellation is a terminal observation; waiter cancellation stops resumption. Reject an invalid dependency without publishing a fake target terminal. Scope, drain and failure ordering remain scheduler responsibilities.

## Risks / Trade-offs

This is deliberately narrower than arbitrary Task arguments, multi-site bodies, nested launches, dropped direct handles or general generics. Runtime behavior requires separate evidence. To roll back, drain the isolated process and return to the complete preceding toolchain and its matching archives. Never transplant frames, downgrade a package header or enable the experiment by default.
