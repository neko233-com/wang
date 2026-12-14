## ADDED Requirements

### Requirement: Typed binary64 bit reinterpretation
`Math.Float64ToBits(float64) -> uint64` and `Math.Float64FromBits(uint64) -> float64` MUST evaluate their operand once and preserve finite values, subnormals, signed zeros, and infinities as exact binary64 words. Numeric NaNs MUST use a positive quiet NaN with the word `0x7ff8000000000000`. Math module policy MUST apply; numeric casts and raw storage MUST remain unchanged.

#### Scenario: Exact signed words
- **WHEN** a finite or infinite value or signed zero crosses the typed bitcast boundary
- **THEN** the VM and Cranelift preserve the bit representation including the sign bit.

#### Scenario: Any NaN crosses the numeric boundary
- **WHEN** an arbitrary signed quiet or signaling NaN word enters the float64 numeric domain
- **THEN** the result is a canonical quiet NaN and the caller's raw word remains unchanged.

#### Scenario: Math module is unavailable
- **WHEN** a bitcast call is checked without permission to use Math
- **THEN** the call is rejected.
