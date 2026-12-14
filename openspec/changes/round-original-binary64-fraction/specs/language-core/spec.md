## ADDED Requirements

### Requirement: Math.Round binary64 edge semantics

`Math.Round` MUST round the original binary64 value to the nearest integer-valued float, with halfway cases away from zero. It MUST preserve signed zero, produce negative zero for negative inputs rounded to zero, and pass through integral and nonfinite values. NaN payload preservation is not promised.

#### Scenario: Adjacent values around a half-integer
- **WHEN** the input is exactly 0.5 or its immediately smaller binary64 neighbor, with either sign
- **THEN** exact ties round away from zero and adjacent values toward zero produce the corresponding signed zero.

#### Scenario: Already integral and nonfinite inputs
- **WHEN** the input is already integral above the last fractional binary64 binade, signed zero, infinity or NaN
- **THEN** its value remains unchanged, with the existing canonical NaN bit observation.
