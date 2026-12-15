## Decision

Use a single cold call classification over the resolved call IR: no invocation, a finite set of checked targets, or unproven. No invocation is for the optional absent predicate and the proven fresh empty receiver, after scanning all operands. It does not cover a sequence stored in another variable merely because its initializer looked empty.

Index global callback identities in the actual initialization order. A slot must be immutable, non-hot and have the same checked function type as its initializer. Roots must identify a concrete ordinary synchronous source function by its resolved module and name. An alias can only reuse a previously indexed same-type global. Local immutable aliases reuse the same identity and readiness condition. Neither indexing the value nor reading it creates a call by itself.

Attach the global dependency to the invocation independently of syntax and expand it only if its rank precedes the current initializer. Ordinary operand reads already record an unready slot. Function summaries retain their existing context keys: the check against the root rank happens before traversal, not when caching another root's summary.

## Scope

This stage does not finalize the policy for unproven calls. It does not add a native representation for globally stored function values, invoke user code while checking, infer targets through erasure, or establish dynamic interface/global state or reflection boundaries. Revert as a unit without a runtime or ABI migration.
