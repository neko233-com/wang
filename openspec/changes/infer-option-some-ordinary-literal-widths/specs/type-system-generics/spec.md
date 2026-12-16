## ADDED Requirements

### Requirement: Ordinary scalar literal settlement for inferred Option.Some

Without an expected Option layout, Option.Some MUST use ordinary literal settlement to select an existing supported scalar payload layout. Explicit layouts and typed operands MUST retain their current rules. This inference MUST NOT introduce unsigned context, implicit erasure, a new owning payload, or any Result layout change.

#### Scenario: Inferred wide signed and floating values retain their bits
- **GIVEN** an inferred Some with a signed integer beyond int32 or an untyped decimal literal
- **WHEN** it is stored as a local and matched
- **THEN** its existing int64 or float64 layout preserves the checked value and bits

#### Scenario: Explicit lane and unsupported contexts still control
- **GIVEN** an out-of-range explicit narrow payload, an uncontextualized unsigned-only magnitude, or an erased destination
- **WHEN** the Option expression is checked
- **THEN** the usual range or context diagnostic is preserved
