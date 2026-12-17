## ADDED Requirements

### Requirement: Explicit generic class integer slots contextualize bare integer literals

An explicit scalar tuple in an already admitted readonly generic class constructor MUST supply the ordinary integer range context to a bare integer literal (including a pure sign chain) for its exact named integer field. It MUST NOT convert typed or erased expressions, contextualize inferred constructors, or alter nominal instance sharing or evaluation order.

#### Scenario: Narrow bounds and a full uint64 magnitude

- **WHEN** explicit int8, uint16, or uint64 fields receive fitting bare integers
- **THEN** the existing checker records the exact width and stock VM and Win64 native execution observe the same scalar value

#### Scenario: Overflow and non-literal conversion remain refused

- **WHEN** the bare integer exceeds the chosen range, or a typed width mismatch, erased value, or arithmetic expression would need contextual conversion
- **THEN** diagnostic checking refuses the construction before any native output is written
