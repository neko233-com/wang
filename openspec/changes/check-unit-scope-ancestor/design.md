## Context

The original scope control launches a linked parent, sends that exact handle back to its callback and publishes a child observer. The callback's body may exit before the child runs, but the parent is still draining it. The child's captured parent is valid data. Waiting on it would deadlock.

## Decisions

1. Prove the single private driver edge from main, a joined empty prerequisite and three fresh, mutually exclusive channels with capacity one. Prove the self send/receive, exact argument positions of the direct start, ordered child publication, two joins and final answer read. Literal traces cannot substitute another effect. Reject extra incoming edges, escapes, crossed channels or a different Task at either end.
2. Inspect the resolved direct await in the child only after proving the route to slot 1. Reject it with `E_ASYNC_ANCESTOR` on the expression before constructing a Unit plan. Do not infer ancestry from a variable name, alias, argument type or numeric ID. An unproved route stays `E_ASYNC_UNPROVEN`.
3. In the positive program, PC1 awaits slot 0, a completed independent prerequisite. Only the checked Ready projection is true. Keep the real zero-argument Join on slot 1, its receiver, both branches and their TrySend values. No second wait, spill, nested launch, folded false or terminal substitute. The one-site storage layout shared with a resumed parent does not entitle this worker to launch another child.
4. At execution require the actual current parent, original handles and one-use publication right. Before linking a waiter or scheduling a typed delivery, test only the selected operand under the existing cancellation ordering. A confirmed cycle retires the invalid frame with no dispatch of user code, fabricated outcome or mutation of an unrelated target. Release resources and account for the owner's child exactly once. A cancelled frame must not regain authority via a late delivery.
5. Reconstruct the proof from checked source on cold read; never serialize it as a runtime permit. Keep the old full control and matching prior compiler/runtime pair as the rollback. Do not mix private COFF generations.

## Non-goals

No public dialect activation, full mixed-scope migration, arbitrary wait graph, detached work, cross-platform certification or unrelated root-error recovery.
