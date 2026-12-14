## Why

A binary64 consumer could change the evaluated width of typed float32 arithmetic, either by promoting both inputs during checking or by replacing the result type after checking. The source VM and actual Win64 PE agreed on incorrect values in both cases.

## What changes

- Preserve independently typed binary32 operands under a wider binary arithmetic hint, without changing literal context.
- Keep checked width for binary scalar add/subtract/multiply/divide and lower these operations in actual binary32.
- Preserve scalar value carrier, runtime API, and all existing mixed-width promotion rules.

## Capabilities

### Modified Capabilities

- `type-system-generics`: define when checked binary32 scalar arithmetic rounds.

## Impact

Checker numeric argument hints, shared Compute, interpreter, Cranelift and tests. No remainder, unary-rule, compound assignment, SIMD, reduction API, fusion, or other floating-operation changes.
