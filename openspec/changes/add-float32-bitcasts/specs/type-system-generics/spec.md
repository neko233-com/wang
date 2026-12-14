## ADDED Requirements

### Requirement: Typed binary32 bit reinterpretation
`Math.Float32ToBits(float32) -> uint32` and `Math.Float32FromBits(uint32) -> float32` MUST evaluate their operand once and preserve the binary32 representation of finite values, subnormals, signed zeros and infinities. Numeric NaNs MUST round-trip as 0x7fc00000. The operations MUST obey Math module policy; raw stored words and numeric casts remain unchanged.

#### Scenario: Exact finite and signed-zero conversion
- **WHEN** a binary32 value is converted to a word and back
- **THEN** VM and Cranelift agree for finite values, subnormals, infinities and signed zero.

#### Scenario: A NaN word enters the numeric domain
- **WHEN** a raw word represents any signed signaling or quiet NaN
- **THEN** its numeric conversion yields NaN and conversion back returns 0x7fc00000; the source raw word is not changed.

#### Scenario: Module policy
- **WHEN** Math is denied
- **THEN** direct bitcasts are denied, while permitted raw-only SoA use has no Math dependency.
