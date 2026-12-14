## Context

The worker's three await expressions correspond to the first, repeated and exit task parameters. Each await consumes its own nominal match immediately. A Ready case projects to true; Cancelled and Failed project to false, not to a protocol error. The middle operand is a captured Task, not a selector expression. An iteration reuses its static expression IDs but must never reuse a delivered callback.

## Decisions

1. Authenticate a single root Range and literal signed I32 bounds `0..N`, 1 ≤ N ≤ 8. Reject unknown bounds, entry effects interleaved with suspension, extra waits, continue, assignments, hidden owners and target substitution. Use the checked Range LoopId and exact Break destination, never just a branch index. The two profiles require distinct checked helper bodies and direct entry signatures, not specific source names, checksums or trip counts.
2. At PC1 initialize bit 0 for induction, bit 1 for the initial bool, bit 2 for a retained clone of the owner and bit 3 for its I64 payload. In the loop only the lexically scoped I32 counter shadows that payload. The helper argument widens losslessly to int. A second clone exists only during the current step. The convergence uses the restored root value, never the discarded counter.
3. PC2 consumes a fresh delivery for the current epoch. A true guard is an exact single Break that skips the suffix. A false guard and unguarded execution run the rest of the step, then either rearm or exhaust. Validate the step-local I32 and post-loop I64 operations separately. Induction cannot overflow: its greatest current value is 7 and the greatest incremented value is 8. User arithmetic retains ordinary checked-width semantics and cannot write the counter.
4. Private execution must check cursor and remaining budget together before a repeated delivery. The invariant is `0 <= remaining < N` and `cursor == N-1-remaining`. A self-edge decrements remaining exactly once and requires remaining > 0. A guard may leave early only on its authenticated Break. Its private Win64 marker is not part of the checked selectors. An invalid epoch cannot be projected as a TaskOutcome. Do not publish an exit, run the suffix or rearm after fault or winning cancellation.
5. Entry belongs to one immutable direct start in a private synchronous driver: (int) for exhaustion, (int, bool) for guarded. Reprove all incoming direct call IDs from top-level main statements. A plain three-site driver, a scoped transport or a checked marker copied without its source does not authorize a repeat.

## Limits and rollback

No writeback slot, alternate target, second guard, additional induction variable or nested loop is authorized here. A future mutable range must separately authenticate the Store destination and operator, path-sensitive writeback at break and exhaustion, and arithmetic traps before commit. Revert to the previous matching isolated compiler/runtime pair if any typed or legacy control diverges.
