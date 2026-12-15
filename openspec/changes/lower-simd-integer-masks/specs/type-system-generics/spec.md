## ADDED Requirements

### Requirement: Packed int32 vector mask pipeline

Ordinary checked calls to `Simd.LessInt32`, `Simd.SelectInt32` and `Simd.MaskBits` MUST use concrete int32x4 inputs evaluated once in source order. Signed comparison produces -1 or 0 per lane. Selection copies the whole true lane for any nonzero mask and the false lane for zero. MaskBits returns uint32 with bit i set exactly for nonzero lane i, where lane zero maps to the least significant bit. Simd policy and existing effect restrictions still apply.

#### Scenario: Signed compare can become a scalar decision
- **WHEN** four signed integer lanes compare below, equal to or above their corresponding inputs
- **THEN** only strictly smaller lanes obtain -1; a mask compressed from that vector has just those lane bits set, with all bits 4 through 31 zero

#### Scenario: Masks are not sign bits or blends
- **WHEN** a mask contains a mix of positive, negative and zero lanes, including even positive values
- **THEN** every nonzero lane is true for both operations; selection copies an entire lane and MaskBits does not use only the input lane's sign, least significant bit or byte order

#### Scenario: Native registers remain packed
- **WHEN** an ordinary checked Win64 native call feeds a predicate result through the mask pipeline
- **THEN** it uses packed vector comparisons and selection, then a vector-to-scalar mask operation, with no implicit lane extraction, allocation, or runtime helper. No additional task, FFI, effect, or storage shapes are admitted.
