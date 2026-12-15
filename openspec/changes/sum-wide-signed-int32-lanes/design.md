## Arithmetic and lowering

The checked call evaluates its only ordinary int32x4 operand once and returns int64. The VM converts each signed lane to int64 before summing. The native path sign-extends the low and high pairs to I64X2 and adds them across the pairs, producing [a+c,b+d]. It swaps those two complete i64 lanes using a byte-view shuffle, adds the pair sums, then extracts lane zero once. Nothing is added at 32-bit width or interpreted as unsigned. A partial sum of two signed lanes is in [-4294967296,4294967294], so all i64 intermediate operations and the total are exact.

The native code uses the existing checked ordinary default Win64 path, not a helper call, heap object, scalar loop or new ISA feature gate. The SSE2 baseline provides the widening, packed addition and shuffle. There is no new runtime allocation, but this does not admit the operation to checked effect annotations or scoped task proofs. No other reduction or operator is changed.
