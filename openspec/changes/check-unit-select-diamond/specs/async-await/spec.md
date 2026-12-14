## ADDED Requirements

### Requirement: Typed branch identity survives one lexical selection

The isolated implementation SHALL bind the ordered predicate and both lexical destinations to a checked single-selection Unit graph. An unordered adjacency mask MUST NOT authorize a branch.

#### Scenario: Only the selected operand is awaited

- **WHEN** the initial delivery projects to a bool and the predicate returns
- **THEN** execution SHALL commit only the indicated arm, register only its selected wait and permit a single convergence after that arm finishes.

#### Scenario: The predicate or a selected arm fails

- **WHEN** the condition faults before selection or the entered arm faults before convergence
- **THEN** the failure SHALL bypass remaining effects and convergence, without retaining an arm-local owner, cancelling the other target or replaying the condition.

#### Scenario: A projection or directed edge is stale

- **WHEN** a nominal projection, predicate identity, true or false path, spill profile, operand or authorized owner differs from the checked program
- **THEN** admission SHALL reject the graph even when its packed adjacency and target words match.
