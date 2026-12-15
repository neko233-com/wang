## ADDED Requirements

### Requirement: Recoverable fixed decimal rounding

decimal.try_round(s, places, mode) MUST use the same input grammar, scale limits and eight rounding modes as decimal.round. Success returns ok=true, empty code and the same fixed-scale value. A format, scale, mode or exactness error MUST return ok=false, empty value and its code, without panicking for that semantic error. Legacy round keeps its existing result and panic behavior; general divide remains unchanged.

#### Scenario: Preserve rounding, scale and sign
- **WHEN** the same valid input and mode are used at both entries
- **THEN** extra zeros, carry, truncated zero and ties-to-even agree exactly as decimal text, without conversion through binary floating point.

#### Scenario: Reject without exposing a partial value
- **WHEN** more than one check would fail
- **THEN** validation selects the first of invalid_places, invalid_mode, invalid_number, source_places_out_of_range, and rounding_required. A failure publishes no partial value.
