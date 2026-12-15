## ADDED Requirements

### Requirement: Ordinary Option can carry scalar floating samples

Ordinary synchronous checked Wang functions and initialized locals SHALL admit `Option<float32>` and `Option<float64>` through the existing Some/None carrier. Presence SHALL be independent of every payload bit. Same-width equality SHALL compare presence and then use ordinary floating equality. This SHALL NOT broaden Result, storage, erasure, ownership or ABI/host contexts.

#### Scenario: A sample is absent or has a floating value

- **WHEN** ordinary checked functions pass or return floating Option and match its Some or None variant
- **THEN** a present sample is bound only in Some with the same checked width and value
- **AND** zero, negative zero, subnormal values and NaN are not absence
- **AND** the existing public bit-conversion and NaN observability rules are unchanged

#### Scenario: Floating Option equality is not raw carrier equality

- **WHEN** comparing two Options of the same floating payload width
- **THEN** None equals None, None differs from Some, and two Some values compare as ordinary floats
- **AND** signed zeros compare equal and a present NaN does not compare equal to itself
