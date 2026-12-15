## ADDED Requirements

### Requirement: Ordered binary32 column dot product

`soa_float.dot_bits(left, left_start, right, right_start, count)` MUST check both row windows before reading any element and never write either column. From positive zero it MUST sum products in increasing relative row order, rounding each multiply and each add to binary32 separately. Complete four-row blocks use checked SIMD products; only the remaining rows use scalar products. The return type is `Result<uint32, int32>`, with success bits from `Math.Float32ToBits`.

#### Scenario: Reject without producing a partial result

- **WHEN** count is negative or a window has inconsistent storage, a start outside zero through rows, or count greater than rows minus start
- **THEN** reject in priority order: Err(1) for negative count, Err(2) for left, Err(3) for right, without overflowing when a start or count is INT32_MAX

#### Scenario: Empty and overlapping windows

- **WHEN** two starts equal their column lengths and count is zero
- **THEN** return Ok(0); overlapping reads of rows 0 through 4 and 1 through 5 of the same column [1, 2, 3, 4, 5, 6] instead give Ok(0x428c0000) for 70

#### Scenario: Block boundary and scalar tail

- **WHEN** products at different row offsets are [B, 1, -B, B, 1, -B, 3, 2, 5] with B = 2^24
- **THEN** the first eight products give 5 and all nine give 10, without resetting the sum between blocks, fusing multiply-add or reading padding

#### Scenario: Exceptional values are data

- **WHEN** the sum becomes NaN from a NaN operand or opposite infinities
- **THEN** return Ok(0x7fc00000) and leave all input bits, including raw NaN payloads, unchanged
