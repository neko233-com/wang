## ADDED Requirements

### Requirement: Explicit checked SIMD packed int32 words

The eight explicit SIMD word operations MUST take concrete int32x4 values in ordinary synchronous code, evaluate vector inputs once in source order, and act independently on each 32-bit word. Shift counts MUST be literals from 0 to 31. Default Win64 MUST use packed lowering without requiring extensions beyond SSE2. Existing Simd authority and effect restrictions MUST remain.

#### Scenario: Independent word logic and arbitrary bitfields
- **WHEN** BitAndInt32, BitOrInt32, BitXorInt32 or BitNotInt32 receives packed words, including high bits
- **THEN** it applies the indicated operation within each lane without changing lane order
- **WHEN** BitSelectInt32 receives a mask and two packed inputs
- **THEN** each one bit selects the corresponding bit of the first input and each zero bit selects that bit of the second; SelectInt32 retains its zero/nonzero whole-lane rule

#### Scenario: Static shifts have explicit signedness and width
- **WHEN** ShiftLeftInt32, ShiftRightLogicalInt32 or ShiftRightArithmeticInt32 receives a literal count in 0..31
- **THEN** all lanes shift by that count, respectively discarding left overflow, zero-filling right, or sign-filling right; count zero preserves the original lane

#### Scenario: No fallback for unsupported word operations
- **WHEN** a count is out of range or not a literal, an input is not concrete int32x4, Simd is denied, or an unproved scope is checked
- **THEN** the checker refuses the operation without wrapping the count, boxing values, or changing float, cast, scope or effect policy

#### Scenario: Packed native execution
- **WHEN** ordinary Win64 AOT code lowers these operations
- **THEN** it works on packed words without scalar lane extraction/reconstruction or an allocated buffer, and the shift count is not an executable source operand
