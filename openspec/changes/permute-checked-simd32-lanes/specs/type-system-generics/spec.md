## ADDED Requirements

### Requirement: Explicit checked SIMD32 lane order

Simd.PermuteInt32 and Simd.PermuteFloat32 MUST take one exact vector by value and four literal selectors in 0..3. The vector MUST evaluate once; destination lane i copies the entire source lane named by selector i. Repeated selectors are valid. The operations MUST NOT introduce numeric conversions, memory buffers, runtime selectors, or additional effect authority.

#### Scenario: Nontrivial integer reorder and repetition
- **WHEN** a caller names source lanes in a changed order or repeats a source lane
- **THEN** the result has the stated lane order, while the original vector remains unchanged

#### Scenario: Raw binary32 lane words survive
- **WHEN** a binary32 input contains signed zero, subnormal values, infinities or NaN payloads
- **THEN** the selected output words are bit-exact in lane order, including when a NaN lane is repeated

#### Scenario: Actual default Win64 packed lowering
- **WHEN** the default Win64 backend lowers either admitted permutation
- **THEN** it uses the sole packed source and whole 32-bit immediate selection groups, not scalar extraction and rebuild or a CPU extension beyond the target baseline

#### Scenario: No dynamic or unauthorized selectors
- **WHEN** invalid or nonliteral selectors, erased sources, disabled Simd authority or unproved scopes are checked
- **THEN** the operation is refused without a runtime fallback
