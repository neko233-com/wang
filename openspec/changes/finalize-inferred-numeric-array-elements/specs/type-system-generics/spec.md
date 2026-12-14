## ADDED Requirements

### Requirement: Inferred numeric array element representation
Numeric literals in an inferred array MUST be validated and lowered under its final element type. A concrete numeric element establishes the normal assignment context; literal-only arrays use float64 if any literal is floating, otherwise int32 or int64 by fit. Out-of-range signed or unsigned literals MUST be diagnosed before execution. Explicit array and list contexts retain normal assignment rules.

#### Scenario: A float element resolves an earlier integer literal
- **WHEN** an inferred array combines provisional integer and float literals
- **THEN** VM and native both materialize the earlier integer as the finalized float value.

#### Scenario: A typed element requires a narrow carrier
- **WHEN** a typed int8 or uint8 element establishes an inferred array's type
- **THEN** a signed or unsigned literal outside that carrier's range is rejected irrespective of its position.

#### Scenario: Float32 finality
- **WHEN** a float32 element resolves a provisional numeric literal
- **THEN** its float32 rounding is visible before the inferred array element is read.
