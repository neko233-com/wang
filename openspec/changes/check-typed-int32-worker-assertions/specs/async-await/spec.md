## ADDED Requirements

### Requirement: Finite Int32 workers can assert a signed literal comparison

An already eligible finite Int32 worker MAY execute one checked Assert comparing its sole immutable Int32 parameter with one checked signed Int32 literal before its existing bounded pure return. Both operands MUST have checked Int32 identity and the comparison MUST be the resolved Boolean equality, inequality, or signed order operation. Existing unconditional failure and the existing one-shot executor gates MUST remain unchanged.

#### Scenario: A passing assertion retains the typed result
- **WHEN** the admitted worker compares a nonnegative capture with zero and the assertion passes
- **THEN** the source VM and self-linked Win64 PE expose the signed Int32 result only through the existing checked await

#### Scenario: A failed assertion never publishes a result
- **WHEN** the same worker compares a negative capture with zero and the assertion fails
- **THEN** the existing typed failure path reports E_TYPED_TASK_FAILED without executing the caller continuation
- **AND** the original worker and observation ownership use the existing retirement contract

#### Scenario: A broader expression does not gain worker permission
- **WHEN** the assertion uses a general expression, call, cast, mixed width, or dynamic operand instead of the exact immutable parameter and signed literal
- **THEN** the assertion does not qualify this worker for the typed source route
