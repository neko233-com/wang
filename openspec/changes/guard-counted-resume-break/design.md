## Exact local exit

The source-proof form has one plain if with no else, whose sole then instruction is break. The plan lowers the already-checked Body and authenticates the branch's Jump::Break LoopId against the containing lexical Range. It records the statement ordinal, not a textual or inferred numeric destination. Other transfers, extra await expressions, and unclosed guard calls still go through ordinary rejection.

Both backends execute the existing checked branch and jump. VM accepts only the authenticated jump at that ordinal and takes the repeat stage's existing exit successor. PE uses its normal lexical jump cleanup and records the same exit action and outgoing mask without rearming or advancing the index. False proceeds to the remaining statements and original bounded iteration. Faults and cancellation retain their existing cleanup and delivery rules. Owned frame imports are not released by the lexical branch, and iteration-owned locals never cross the exit.

Existing Task selectors, runtime budget, masks and ticket do not change.
