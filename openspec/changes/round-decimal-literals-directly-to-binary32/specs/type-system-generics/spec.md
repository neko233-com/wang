## ADDED Requirements

### Requirement: Direct decimal literal rounding in a checked binary32 slot

An ordinary decimal token checked directly as float32 MUST round from
the original spelling once, to nearest with ties to even. The source VM
and default Win64 AOT MUST observe the same binary32 bits. Binary64
annotations, staged casts from an already typed float64 value, and the
existing finite-binary64 lexical limit MUST remain unchanged.

#### Scenario: Distinguish a direct value from a staged cast

- **WHEN** a decimal is just above a binary32 midpoint but its binary64 rounding is exactly the midpoint
- **THEN** the direct float32 slot uses the next higher binary32 value
- **AND** casting the explicitly stored float64 value still rounds that value to even

#### Scenario: Retain binary32 sign and the source range boundary

- **WHEN** a contextually checked negative zero or a finite binary64 spelling that overflows binary32 is used
- **THEN** the checked numeric bits preserve the expected sign of zero or infinity
- **AND** a token outside the finite binary64 literal range is still refused as E_FLOAT_RANGE
