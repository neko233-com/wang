## ADDED Requirements

### Requirement: Checked explicit binary32 conversions
An explicit `as float32` on a checked scalar integer or floating-point operand MUST evaluate the operand once and round to IEEE-754 binary32 in round-to-nearest, ties-to-even mode before any surrounding binary64 widening. Signed and unsigned integer conversions MUST use the original integer, not a rounded binary64 intermediate. Existing numeric bit observers canonicalize NaN; payloads are not promised.

#### Scenario: Narrowing before widening
- **WHEN** a binary64 argument exactly halfway between 1 and the next binary32 value is cast to float32 in a binary64 return, assignment or call context
- **THEN** the observable widened value is 1, and a value just above the halfway point rounds up.

#### Scenario: Integer midpoint with distinct exact values
- **WHEN** signed or unsigned 64-bit operands are one integer above a binary32 halfway point that cannot be distinguished after first rounding to binary64
- **THEN** source VM, Wang archive VM and Windows native code round the original integer to the upper binary32 value, without changing the rounding of exact ties or operands below the tie.

#### Scenario: Existing rejected inputs
- **WHEN** a Boolean or a string is cast to float32
- **THEN** the ordinary checker rejects it before execution.
