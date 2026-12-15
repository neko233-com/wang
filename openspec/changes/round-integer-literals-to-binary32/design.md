## Context

The integer leaf carries an i64, not a floating-point parse result. Both execution paths previously created a binary64 value first. At 2^53 the binary64 spacing is 2, while binary32 spacing is 2^30. The two choices immediately inside adjacent midpoints can both lose a unit before conversion.

## Goals / Non-Goals

Make the scalar and four-lane argument paths honor their checked width. Do not extend any promotion rule, change decimal float parsing, reinterpret a packed vector, permit partial vector loads or define an implicit parallel reduction.

## Decisions

1. Use one shared IR helper at the two integer-literal consumers. Convert i64 directly to f32 for the narrow width; widening an already rounded binary32 to the existing f64 carrier is exact. A genuine binary64 context still converts i64 to f64 directly.
2. Leave unary negation outside the leaf so negative zero survives. Keep explicit casts, ordinary integer wrapping, the integer-only constant evaluator and the selector for packed operations unchanged. The lexer checks magnitudes through u64; the sole signed-minimum special case remains a signed i64 leaf. A larger positive magnitude needs a uint64 context and an explicit cast. There are no int128 or uint128 scalar types.
3. Use complete 16-byte windows and read only the remaining 0–3 words as scalars. The fixture adds values in source order. This checks one explicit reduction, not compiler vectorization or concurrent ordering.

## Risks / Trade-offs

This corrects values on either side of a tie without a syntax change. Old executables must be rebuilt. Real float64 intermediates, numeric NaN observation, register layout, effects, ABI and the three editors' syntax remain unchanged. Reverting this change restores the previous double rounding.
