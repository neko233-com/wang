## Why

The VM supported floating-point remainder, but a checked float64 or float32 remainder was rejected in native builds. A quotient-and-subtract approximation would lose accuracy or overflow across large exponent differences.

## What Changes

- Add a lazily linked, freestanding exact IEEE binary64 remainder helper used by native floating `%` and `%=`.
- Preserve truncation remainder semantics, signed zero and subnormal results; produce the same canonical quiet NaN in both backends for nonfinite/zero invalid operands.
- Keep the existing float32 narrow boundary, integer guards, ABI and effect proof policy.
