## ADDED Requirements

### Requirement: Numeric binary64 extrema on VM and standalone Win64

VM and standalone Win64 `Math.Min` and `Math.Max` on float64 MUST return the numeric operand for one NaN in either position. Two NaNs MUST give NaN with canonical `Math.Float64ToBits` observation, not a guaranteed sign or payload. Mixed zeros give -0 for Min and +0 for Max. All other numeric pairs retain their extrema. Ordered comparisons and SIMD are unchanged.

#### Scenario: Missing samples do not erase numeric bounds
- **WHEN** an ordered fold includes a NaN before and after the samples 12 and -3
- **THEN** the resulting bounds are -3 and 12; an all-NaN pair observes `0x7ff8000000000000` through `Math.Float64ToBits` for both functions

#### Scenario: Signed zero tie and adjacent samples
- **WHEN** either order of positive and negative zero is passed to both functions
- **THEN** their minimum bits are `0x8000000000000000` and maximum bits are `0`; replacing negative zero with the smallest negative subnormal selects that subnormal as minimum

#### Scenario: Infinities, equal inputs and exact operands
- **WHEN** operands include infinities, equal finite values, same-sign zeros or the boundary between normal and subnormal numbers
- **THEN** both operations select the expected numeric operand without rounding or changing its sign
