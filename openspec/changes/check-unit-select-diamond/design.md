## Context

The same reachability bits describe opposite choices. Likewise a three-Task branch returning to its first capture and a previous three-site chain share a selector word. Neither quantity is a proof of the effect to execute.

## Decisions

1. Admit one immutable root binding. The retained form requires a private synchronous (bool, int) driver called directly from main; the four-Task form binds in main. No detached, hidden, duplicate or reentrant start. This does not generalize existing driver signatures.
2. PC1 consumes one real terminal delivery, then selects PC2 (true) or PC3 (false). Each arm jumps to PC4, which stops. Each wait is followed by an exhaustive nominal projection: Ready is true, Cancelled and Failed are false. Never carry a nominal delivery in a spill or promote the nonselected Task to a dependency.
3. Recompute the ordered projection from the source and checked instructions. Authenticate condition ID, helper target and arguments, lexical paths, effect order, site ranges, operand and match IDs, and spill storage. Every helper and both arms still pass the independent cleanup scan. Evaluate the condition once before committing the next PC and spills.
4. In the retained form, PC1 saves the projected bool, a retained clone of the captured Arc<int> and its int value. Arm-local clones never cross an edge. In the four-Task form only the initial bool survives. On a condition or arm failure do not evaluate another arm or converge. Release each retained value exactly once, preserving cancellation priority.
5. Reconstruct the proof on cold load; no runtime identity comes from a file. Keep the unchanged branch controls and previous matching compiler/runtime pair for rollback.

## Non-goals

No conditional scoped race, nested diamonds, loop or generalized effect admission. No default switch or production readiness claim.
