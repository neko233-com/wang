## Context

On Windows 795cb1c both source VM and freshly generated native PE widened `return x as float32` without first narrowing. For a binary64 input with bits `0x3ff0000010000000` (the halfway point), both returned the input bits. Both also returned `0x5f000000` for unsigned `2^63 + 2^39 + 1` instead of `0x5f000001`, due to a binary64 intermediate.

## Decisions

- Shared checked Compute metadata stores binary32 and the exact signed, unsigned or floating operand family before contextual coercion. Do not re-read source tokens or infer an opcode from the consumer type.
- VM rounds directly from the original numeric carrier. Cranelift lowers to an F32 conversion first, then widens the already rounded result into the existing internal F64 carrier.
- The checked operation binds one operand, once. No new runtime helper, public symbol, encoding, or VM archive format.
- Keep other casts, implicit numeric conversions, floating arithmetic, constant evaluation coverage, Any/erased casts, text parsing and Task policies unchanged. This corrects explicit casts only. Existing NaN bit observers still canonicalize; this is not a NaN payload guarantee.

## Verification

Read actual numeric bits, not display strings. Verify below/tie/above for signed and unsigned int64, binary64 ties, binary32 underflow/subnormal/overflow/canonical NaN, widened use and single operand evaluation in a real Win64 PE and both VM inputs. Negative checker coverage preserves Boolean and string refusal.
