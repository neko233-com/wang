## Types and effects

The existing resolved Simd namespace controls these calls. Every operand must already be exactly int32x4; no automatic conversion from scalar, float32x4, any or an erased generic type. The comparison and selection return int32x4. MaskBits alone returns uint32. Each input is evaluated once before applying its operation, even in a selection that would choose one side for all four lanes. Ordinary synchronous admission and the existing effect/checked-task refusal remain distinct from the hardware's non-allocating implementation.

## Two backends, one lane rule

In the interpreter, a bounded four-lane walk compares signed integers, copies the whole selected lane, and sets bit i from lane i. Cranelift retains I32X4 for comparisons, including the nonzero normalization, and uses bitselect for whole-lane selection. The canonical -1/0 lanes then feed vhigh_bits and a zero extension to the existing scalar carrier. Nonzero normalization before extracting lane high bits is mandatory for arbitrary true inputs such as 1 and 2. The locked x64 lowerer already maps the four-lane reduction to a packed move-mask instruction with a baseline SSE spelling, without requiring AVX. Object evidence allows the existing equivalent AVX encoding when selected by the normal target builder.

An ordinary float predicate already produces int32x4 and therefore composes with MaskBits. Its prior ordered/NaN rule is unchanged. No implicit scalar/vector conversion, new vector load/store or tail behavior, new bitwise syntax, allocator path, C runtime, FFI, stronger effect contract, or generic strict floating/deterministic mode is introduced.

## Archive boundary

For an otherwise package-free source, the existing resolved Simd operations cause ABI 2 to declare exactly Simd via the required capability rules, with one archived module and no package import edges. No archive format or policy adjustment is required.
