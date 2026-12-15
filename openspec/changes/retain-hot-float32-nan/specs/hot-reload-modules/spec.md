## ADDED Requirements

### Requirement: Retain same-type hot float32 NaN

A preserving VM update MUST retain an existing NaN unchanged when the old and candidate checked slots are both float32. It MUST NOT infer a float32 source from its runtime carrier. Float64 NaN and inexact finite values MUST still be refused when narrowing to float32.

#### Scenario: Same-type retained data and new program

- **GIVEN** hot float32 slots contain a canonical numeric NaN and negative zero
- **WHEN** the compatible candidate supplies different initializers and prints the slot bits
- **THEN** the new code observes the previously stored NaN and negative-zero bits

#### Scenario: Refused narrowing does not publish

- **WHEN** the candidate requests float32 for a prior float64 NaN or inexact finite value
- **THEN** the old checked program and bits stay installed, and an independent cold load still uses the candidate initializer
