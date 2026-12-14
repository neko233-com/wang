## Context

The Task.AfterMs controls already exercise a true root timer, an explicitly cancelled root timer, a scope-owned ordinary timer, invalid computed delays and a discarded observer. Only the four direct observer starts are in scope. The ordinary owner and worker retain their existing semantics.

## Decisions

1. The producer and direct argument must be the same immutable local in the entry body. Rebuild checked statement order, unique expression IDs, references and all reads of both handles from cached instructions and fresh lowering. Require a top-level synchronous main, no other entry or observer reference, no alias, no mutation, and an exact adjacent observation window. This is a lexical proof, not a whitelist of source names, filenames or digests.
2. Ready accepts a valid literal delay and a positive observer Join, or one final discarded direct call at the end of main. The root still drains that call. Cancelled requires a positive delay, an outstanding timer probe, successful cancellation, negative timer Join, positive observer Join and negative second Cancel. The observed outcome is not synthesized from these expectations: it comes from the real timer.
3. For an invalid dynamic duration, authenticate the checked private I32-to-I32 helper: print that parameter once, then return it. Check the out-of-range argument, preserving the call rather than folding a dynamic failure into a rejected literal. Require IsDone, IsFailed, a rejected Cancel, a negative Join and DeadlineFailureCode equal to 1 before passing that same timer to the observer. Its own assertion also reads that timer, not the new observer handle or a parent.
4. The three workers await slot zero once with no spills or local producer. They distinguish terminal triples in Ready, Cancelled, Failed order: (true,false,false), (true,false,true) and (true,true,false), respectively. The first assertion requires true; the other two require false. This deliberately strengthens the old Boolean projection for the wrong terminal causes, while preserving the original reachable observations. A matching code never replaces the expected terminal kind. Recheck the checked helper closure and the literal output after the assertion.
5. Rebuild the static proof on cold read. Before admission, bind the produced timer to its own checked start and actual handle exactly once. A missing proof or a substituted ordinary Task, callback, local deadline or nested child is not a timer receipt. Unrelated ordinary timers do not create observer permissions. Runtime receipt handling must not evaluate the delay a second time.

## Rollback

Keep this dialect disabled by default. Revert the experimental checker and matching runtime together; retain the original controls. An unsupported source must fail rather than fall back to synchronous evaluation or treat the timer as a nested leaf.
