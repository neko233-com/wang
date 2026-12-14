## ADDED Requirements

### Requirement: Numeric binary64 extrema on VM and standalone Win64

For `Math.Min(a, b)` and `Math.Max(a, b)` on float64 values the VM and standalone Win64 runtime MUST return the non-NaN operand when exactly one operand is NaN, in either order. Two NaNs MUST produce a NaN with the existing canonical `Math.Float64ToBits` observation; there is no raw NaN sign or payload guarantee. For a pair of opposite signed zeros the minimum MUST be negative zero and the maximum positive zero. Same-sign zeros preserve their sign. Other numeric operands, including subnormals and infinities, retain ordinary numeric extrema. This does not change the ordered comparison operators or specify SIMD reductions.

#### Scenario: Missing samples do not erase numeric bounds
- **WHEN** an ordered fold includes a NaN before and after the samples 12 and -3
- **THEN** the resulting bounds are -3 and 12; an all-NaN pair observes `0x7ff8000000000000` through `Math.Float64ToBits` for both functions

#### Scenario: Signed zero tie and adjacent samples
- **WHEN** either order of positive and negative zero is passed to both functions
- **THEN** their minimum bits are `0x8000000000000000` and maximum bits are `0`; replacing negative zero with the smallest negative subnormal selects that subnormal as minimum

#### Scenario: Infinities, equal inputs and exact operands
- **WHEN** operands include infinities, equal finite values, same-sign zeros or the boundary between normal and subnormal numbers
- **THEN** both operations select the expected numeric operand without rounding or changing its sign
