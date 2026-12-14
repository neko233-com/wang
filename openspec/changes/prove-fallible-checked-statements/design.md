## Decisions

- Read the current checked Body; preserve the existing proof policy for proof roots, supported calls, exact await IDs and result/parameter ownership. Bindings still distinguish local ownership from other expression positions.
- Legacy Fallible checks the shared conservative prefix, which includes returns and their operands. Conditional branches and loops are checked conservatively. Full source typing and collection of launch sites still happen independently.
- Store writes check the checked place itself first. Owned reassignment remains unsupported; resumable global/index destinations are explicitly rejected even when they have no evaluated target expression. Then check Store operands in actual execution order.
- Resumable visits the full checked instructions of both the worker and its helpers; a lexical transfer is not authority to waive source-shaped tail restrictions. No new approvals for unsupported/dynamic call edges.
