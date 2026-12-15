## ADDED Requirements

### Requirement: Explicit SIMD Int32 extrema and clamp

In the existing ordinary integer-mask scope, Simd.MinInt32, Simd.MaxInt32 and Simd.ClampInt32 MUST evaluate concrete int32x4 operands once in source order and return one int32x4. Each lane uses signed ordering; clamp is min(max(value, lo), hi). Win64 MUST use packed lowering without requiring SSE4.1. Simd authority, pruning and effect restrictions MUST remain unchanged.

#### Scenario: Signed values and inverted bounds

- **WHEN** operands contain negative words, signed extrema, equal bounds or a lower bound above its upper bound
- **THEN** each lane follows the signed composition without overflow, trap, bound swapping, or dependency on other lanes, and an inverted lane returns its upper argument

#### Scenario: A small packed atlas sample has a scalar remainder

- **WHEN** a caller clips four coordinates together and handles the last one to three coordinates separately before using its checked byte copy
- **THEN** the packed coordinate results match signed scalar clipping without modifying the existing copy checks or neighboring bytes
