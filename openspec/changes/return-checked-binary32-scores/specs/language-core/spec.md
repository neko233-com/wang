## ADDED Requirements

### Requirement: A checked binary32 score has a recoverable Result

For ordinary checked synchronous Wang, `Result<float32, int32>` SHALL reuse the existing packed scalar Result carrier. Matching and `Result.Try` SHALL preserve the selected payload, exact error type, and ordinary return cleanup. Equality SHALL compare tags first and use IEEE equality on `Ok` or int32 equality on `Err`. Other float Result layouts and existing ownership and ABI exclusions stay unchanged.

#### Scenario: Compare only the active score variant

- **WHEN** ordinary locals hold `Ok(+0)`, `Ok(-0)`, `Ok(NaN)`, and `Err(0)`
- **THEN** the zeros compare equal without changing either value's bits, NaN does not compare equal to itself, and `Ok(0)` differs from `Err(0)`

#### Scenario: The numeric and bit interfaces use the same score

- **WHEN** `soa_float.dot` and `soa_float.dot_bits` receive two ordinary float32 row windows
- **THEN** both retain the same left-fold reduction, bounds error precedence and read-only input. The first returns the numeric score; the second applies the existing float32-to-bits conversion only on success.
