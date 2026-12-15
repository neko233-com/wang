## ADDED Requirements

### Requirement: Same-slot floating literal precision

A checked scalar generic call MUST type provisional floating literals at the precision of a concrete floating operand in the same type parameter, independent of argument order. Without such an operand, floating literals MUST retain their float64 default. Already typed operands MUST match exactly; an integer and a float MUST NOT supply each other with a contextual slot type.

#### Scenario: Same-slot concrete float32

- **GIVEN** a generic equality predicate and a float32 operand equal to 16777216.0
- **WHEN** the other operand is the literal 16777217.0 in either argument position
- **THEN** both calls use the same float32 specialization and compare equal after rounding

#### Scenario: Unanchored and independent ordinal

- **WHEN** a pair of otherwise untyped floating literals fills T and an explicitly typed float32 fills only U
- **THEN** T remains float64 regardless of U

#### Scenario: No silent numeric conversion

- **WHEN** a slot mixes typed float32 and float64, or a typed floating operand with an integer literal
- **THEN** checking rejects it with E_GENERIC_INFERENCE
