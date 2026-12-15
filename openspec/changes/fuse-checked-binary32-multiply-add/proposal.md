## Why

Normal binary32 multiplication and addition round independently. Some lawful geometry, animation and simulation calculations need a deliberate single rounding without a CPU feature or a system math-library requirement.

## What Changes

Add the authorized checked scalar `Math.Fma32` call for three `float32` operands. The VM and native emitter use one bounded, exact integer recipe with fixed output bits for special values. Keep ordinary operators, capability checks, archive format, FFI and existing effect eligibility unchanged. This does not add binary64/SIMD FMA or certify overall numeric determinism.
