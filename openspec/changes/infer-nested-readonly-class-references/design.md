## Checked authority

The existing template proof is unchanged: one or two distinct bare type parameters, one readonly field for each, with at most one direct synchronous getter per field. Only a checked private instance whose origin is a proven readonly class template and whose arguments are all supported scalars can supply a reference slot. An ordinary class, a value struct, an enclosing reference product or an erased value cannot qualify.

## Identity and execution

Use the existing scalar spelling and the enclosing qualified declaration. A reference slot uses a reserved tag and the hexadecimal encoding of its complete canonical checked type key. The encoded child cannot introduce method or parameter separators. Type tuples stay in declaration order, not field spelling order. The existing 64-instance limit counts leaf and enclosing instances together.

The checked ConstructorPlan evaluates each field once in declaration order. The VM passes the original reference value; the default Win64 object path passes the same ordinary reference slot. No second box or copied child is required. Ordinary object construction can still allocate. Nothing in this slice adds public signatures, an ABI, POD layout, reference-count rules, general equality, persistent identity or cross-platform verification.
