## Approach

Check that both literal endpoints have the range's checked signed width and are already canonical at that width. Prove start before end using the existing expression proof. The IR's exclusive comparison is the same signed comparison at both supported widths: a cursor that is still below the canonical end can take one step without a wrap. Keep the induction value abstract.

Represent normal block progress, a function return, and an IR jump as separate exits. Both the block and the range remove their lexical scopes before handling an exit. The range consumes only its own `LoopId`: continue goes through one increment, break does not increment, and return leaves the function. An unmatched transfer or one that reaches a call boundary is unproved. No other kind of loop or error effect is admitted.

Check the complete literal range length against the remaining per-root allowance before entering; charge every actual iteration, including empty bodies and reached jumps, to both the range and ordinary step budgets. A normal early break does not spend unentered iterations, but cannot admit an oversize bound. Root facts still commit only after the entire root is proved to return normally. The old scanner and its diagnostic precedence do not change.
