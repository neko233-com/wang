## Observed baseline

On exact 9b16440, with fresh generated Windows assets, VM and standalone PE both printed binary64 16777217 for a typed float32 add of 16777216 and 1 returned as float64. An inferred typed inner add inside a real wide expression also lost the rounding. A widened multiply/add tree produced -2^-46 instead of +0; a negative subnormal halfway below float32 yielded -2^-150 instead of -0; multiplying the largest finite float32 by two returned a finite binary64 instead of infinity. Fully narrow and independently mixed operations already behaved as expected.

## Decision

- For checked binary +, -, *, / only, a binary64 contextual hint may still type an untyped literal but must not widen an independently checked float32 operand before selecting the operator's width.
- Store a dedicated binary32 operation in Compute before consumer type coercion. VM and Cranelift execute separate binary32 instructions; widen only the completed result to the existing internal value carrier.
- Keep ordinary boolean/integer operations, scalar explicit casts, mixed typed operands, literal inference, remainder, unary rules, compound stores, SIMD, register tier, constant evaluation, ABI and failure policies unchanged.
- This is source tree rounding, not an FMA or parallel reduction implementation. Windows evidence does not certify other hosts.
