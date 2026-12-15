## Decision

Use the checked statement IR to carry a small abstract value per lexical binding: untracked, a set of full nominal class keys, or open. A checked constructor, an already-proven immutable global, or a proved local alias can supply a closed origin. A plain local store replaces the old fact after evaluating its operands. An unknown input to a tracked binding, including at a join, opens the set; a later definite assignment may re-establish it. An unrelated untracked path gains no new authority.

Branch flows join only the states that continue. Break leaves its loop and continue feeds its checked loop head. Loop entry and backedges meet at a fixed point; zero-iteration and break exits retain their own facts. Lexical scope is removed before jump joins. Existing pure Boolean and empty-range checks skip known impossible edges. Return and the returning form of Result propagation have no local continuation.

Keep incoming facts by checked expression root for the existing initializer scan. That scan continues to check operand order, short-circuit and match reachability, and memoizes synchronous effects. A closed receiver set supplies only its methods; an open tracked receiver supplies the full checked implementer set in stable key order. Both use the resolved interface key and selector. This does not infer additional effect edges from arbitrary callbacks, externs, or global mutable values.

## Scope

Only the checker owns this result, with no serialized or runtime witness. Reverting the change restores the prior acceptance boundary without a file-format or ABI change. Generalized unknown synchronous dispatch, whole-program effect completeness, native/host field validation and nullable syntax remain outside this proof.
