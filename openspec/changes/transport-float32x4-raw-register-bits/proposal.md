## Why

Keeping a binary32 vector's exact bits for state checksums or integer masks currently requires a byte buffer and two vector memory operations. Scalar Math.Float32ToBits canonicalizes NaNs, and ordinary as casts deliberately cannot reinterpret vector types.

## What Changes

- Add explicit checked Simd.Float32x4ToRawBits and Simd.Float32x4FromRawBits for by-value lane bit transport.
- Preserve every bit and lane index, including quiet or signaling NaN payloads, signed zeros, subnormals and infinities.
- Keep numerical conversion, ordinary vector casts, effect authority and existing storage rules unchanged.

## Impact

The narrow VM and default Win64 execution paths need no new runtime object, memory operation, allocation, or public ABI. The change makes no promise about additional targets, all SIMD operations, or global determinism.
