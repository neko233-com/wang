## Why

Numeric bit observers deliberately hide NaN payloads. A vector written straight to bytes bypasses those observers, so ordinary SIMD arithmetic is not a reliable producer of reproducible NaN words for snapshots and checksums. Unconditional normalization would add work to existing hot arithmetic.

## What Changes

- Add opt-in checked Simd.AddFloat32Canonical and Simd.MulFloat32Canonical for by-value float32x4 operands.
- On these results only, use one canonical positive quiet NaN word per NaN lane. Preserve every other arithmetic result word.
- Keep ordinary arithmetic, raw vector moves and memory operations unchanged.

## Impact

This is a VM/default Win64 AMD64 arithmetic contract, not a generalized floating-point execution mode. No allocator, runtime asset, ABI, effect policy, hosted or cross-platform guarantee is added.
