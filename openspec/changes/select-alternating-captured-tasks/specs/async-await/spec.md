## ADDED Requirements

### Requirement: A counted resume PC can alternate between two checked captured Tasks

A checked counted range with at least two trips MAY use one leading checked Task join whose operand is an unguarded Boolean match on induction modulo two equaling zero. Each arm SHALL be a different captured Task slot, and both runtime handles SHALL authenticate and be distinct. The proven even/odd selection SHALL register exactly one target per iteration on the same continuation PC, frame and scoped ticket.

#### Scenario: Both alternating targets are independently pending

- **WHEN** the first two iterations select pending even and odd targets
- **THEN** each iteration SHALL park only on its selected target, preserve that target's terminal result, and return the worker before waiting.

#### Scenario: Inherited cancellation at the odd target

- **WHEN** an ancestor cancels while the next selected target is dormant
- **THEN** cancellation SHALL remove only the active subscription and release the frame using existing scope ownership without cancelling either awaited target.

#### Scenario: Malformed selector or aliased capture

- **WHEN** a predicate, arm, captured slot or private descriptor lies outside the checked shape, or both captured slots contain the same handle
- **THEN** checking or admission SHALL fail explicitly without a partially registered continuation.
