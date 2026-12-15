## ADDED Requirements

### Requirement: Explicit SIMD binary32 arithmetic with canonical NaN words

Simd.AddFloat32Canonical and Simd.MulFloat32Canonical MUST take concrete float32x4 values once in source order. Each lane rounds as its separate binary32 operation in the default environment. Arithmetic NaN MUST produce 0x7fc00000 in raw storage; every other computed word MUST remain unchanged. The ordinary operations, raw copies and effect eligibility MUST remain unchanged.

#### Scenario: Raw storage after explicit arithmetic
- **WHEN** input lanes contain NaN payloads or the arithmetic produces a NaN, mixed with signed zeros, subnormals, finite results and infinities
- **THEN** a raw store writes the positive quiet NaN word in exactly the NaN result lanes and the arithmetic result word in every other lane

#### Scenario: Explicit operation boundaries and raw copy
- **WHEN** the checked program separately multiplies then adds with the canonical operations, or transports an untouched value through vector selection, loads and stores
- **THEN** the arithmetic does not fuse and the transport preserves the selected original words including any NaN payload; existing ordinary arithmetic does not acquire a canonical-NaN promise

#### Scenario: Checked scope and true packing
- **WHEN** the program calls the two names in an unproved annotation or asynchronous context, or lowers an admitted call through default Win64 AMD64
- **THEN** invalid checked scopes are refused and admitted native calls retain packed arithmetic and packed result bit selection, without allocation or boxed/scalar lane transport
