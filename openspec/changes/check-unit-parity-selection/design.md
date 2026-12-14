## Context

The direct start is a unique immutable binding in the entry function. It captures four Task values in order: first, even, odd, last. The middle arguments must be different names; launch must also reject distinct names referring to one actual handle. The worker cannot request a scoped parent or a second launch.

## Decisions

1. Provisional Unit typing attaches only to the exact Match expression ID in the first binding of a signed I32 0..4 iteration. Require lexical, unshadowed Task parameters and ordered unguarded true/false arms. Reject indirect calls, aliases, arbitrary matches and predicates with similar truth tables. No production execution permission follows from this provisional type.
2. Rebind the checked equality and signed remainder by 2 to the induction variable. Enumerate the four values using the bounded nontrapping selector. Require bits 0b1010 for slot 2 and slot 1 otherwise. Preserve the complete operand ID, predicate and arm IDs, and the true arm's parameter name as the primary binding. Compare the cache, fresh lowering and admitted plan; the compact descriptor alone aliases the zero schedule with implicit parity.
3. Match Ready, Cancelled and Failed immediately at each of three lexical sites, projecting true, false and false. Persist only the counter, first projection and signed I32 sum. Each successful PC2 transition writes only the sum. The checked helper produces a signed int from the delivered flag and current index. A compound addition reads the prior sum and normalizes the result into its original width. Print the score, not the sum, and run the two progress checks only in their proved order. Match the final flag and sum at convergence.
4. Register only the selected target using the private remaining-budget state, not a second evaluation of the Wang predicate. Re-entering the same PC or selecting the same terminal target twice still requires a fresh claim. Cancellation or failure before transition cannot expose a partial write, rearm an old ticket or consume an unrelated target.

## Rollback

Return to the matched fixed-target compiler/runtime pair and the original Join control. Keep the default dialect disabled. A package reader must reconstruct authorization from the checked source, not reconstruct a missing predicate or permission from a descriptor.
