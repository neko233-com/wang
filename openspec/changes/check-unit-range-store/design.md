## Context

The counter and the accumulator are distinct. The lexical signed I32 counter is maintained by the repeat transition, never by a user Store. The accumulator is the sole mutable inferred root binding and cannot be shadowed in the iteration. Keep the direct launch in one immutable root binding: a private synchronous (int) driver reached directly from main for the retained byte kernel, or main itself for the owner-free signed kernel.

## Decisions

1. Reuse the checked 0..N proof (1 ≤ N ≤ 8), exactly three captured Task operands, edges 0x602 and a single Branch with no else, targeting the same Range LoopId through a single Break. There is no second delivery, suspension or control transfer inside the step. Consume the current ticket once and immediately match Ready, Cancelled and Failed to true, false and false. The nominal result is never a persisted variable.
2. Authenticate the outer declaration separately from each Store target. Require a checked local of the same scalar width, exact target and RHS expression IDs, operator and checked helper or expression. Compound operations read the old local before evaluating the RHS. Set has no implicit read. A helper used by a store must have the verified signature, checked body and abrupt return path. Ordinary checked arithmetic remains responsible for width normalization and traps.
3. For a retained byte, initialize from a byte-valued constant helper. Each delivered step clones the held Arc and checks readiness. In order: add a helper-supplied byte, set from a checked byte addition using the current sum, then divide by the byte returned from the ordered payload/iteration test. The guard logs the index and compares it with the local payload. The false arm alone reaches the second call to the same increment helper and prints the new sum. At convergence check the two ordered flags and print the saved byte.
4. For the signed kernel, initialize a zero I32 directly. Check each delivered flag before adding the checked index plus a signed literal, log the index and evaluate the equality guard. Only the suffix logs the offset plus index. The final check is short-circuit done AND sum equality. There is no owner in the fourth capture or the third spill.
5. Commit one scalar only on a successful PC2 transition. Save the current value on Break, never the skipped suffix. Drop the induction slot only on exit. Failed arithmetic or winning cancellation cannot publish a partial update, rearm the ticket or run convergence. The temporary Arc must leave scope on all paths; only the held owner and original capture survive a rearm.
6. A matching selector and edge word do not grant write permission. The private Win64 route must independently authenticate width, capture count, guard permission and writeback slot. Reject an unrelated changed root, malformed carrier or mask, and preserve original release ownership. No transport bits enter the checked plan or archive.

## Rollback

Revert to the paired read-only range compiler and runtime. Keep the legacy Join controls and the disabled ordinary dialect unchanged; never rebuild a missing write certificate from a stored selector alone.
