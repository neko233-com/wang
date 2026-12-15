# Return checked binary32 scores

## Why

`soa_float.dot_bits` already computes a binary32 game score, but callers must carry an integer bit word to return the checked value. Recoverable bounds failure should remain distinct from numeric zero and NaN without making ordinary callers decode bits.

## What Changes

- Admit exactly `Result<float32, int32>` in the existing ordinary synchronous inline-sum boundary.
- Add numeric `soa_float.dot`. Keep `dot_bits` as a checked compatibility wrapper over the same body.
- Use tag-first equality with the existing scalar comparison rules. Do not expand storage, erasure, asynchronous, owning temporary, foreign, or public ABI admission.
