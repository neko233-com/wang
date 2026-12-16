## ADDED Requirements

### Requirement: Exact versioned basis-point progress

The Wang progress tool MUST preserve v1 input and output. For explicit v2 input it MUST accept five integer basis-point scores, reject mixed whole-percent score fields and invalid bounds, and preserve exact weighted basis-point ratios over 100 for total and 45 for Windows core. Rounded percent displays MUST use integer arithmetic. Evidence and platform certification MUST NOT be inferred from the estimates.

#### Scenario: PLAN fractions retain their input precision

- **GIVEN** explicit v2 basis-point scores and operator-supplied contract counts
- **WHEN** the report is generated
- **THEN** raw weighted ratios remain exact and separate from rounded two- and four-decimal percent strings

#### Scenario: A receipt cannot raise the estimate

- **GIVEN** a matching optional Windows Stable receipt
- **WHEN** the v2 report is generated
- **THEN** receipt counts are listed separately and do not change any progress or certification
