## Approach

Use the existing checked `Statement::Range` and its `RangeBounds` width and exclusive comparison. Both bounds must be ordinary signed 64-bit integer literals in the checked project. Check the shapes before walking either expression, then prove start and end once in that order. A descending or empty range executes no body; accept only a nonwrapping, statically bounded trip count within the proof allowance.

Each iteration spends one of eight total range steps for this root, in addition to the existing statement/expression budget. Nest the immutable induction binding outside the body's fresh scope. The index has only the existing abstract integer fact; do not fold expressions that depend on its value. Preserve normal block completion or a real return, and let the existing unproved edge handle every executed break, continue, unsupported operation or failure. Check signed increments; the exclusive end guarantees an accepted step cannot overflow.

The transaction is still the whole root. Staged normal writes become facts only once that root itself completes with a result of the checked type. Premature reads retain existing source/reader precedence; unproved roots do not acquire a result or reactivate later proof. The ordinary scanner stays authoritative where it already reports a diagnostic.

## Boundaries

This is not a loop capability check. Two small untyped literals normally infer `int32` and remain outside this first proof. Nonliteral endpoints, while, arbitrary loop transfers, runtime integration and hot/external-state analysis are outside this change.
