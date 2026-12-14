## ADDED Requirements

### Requirement: A bounded Unit repeat may commit only its certified scalar

The isolated implementation SHALL permit a single initialized root scalar to change on a successful checked repeat or exit, only through an authenticated local Store sequence. Every update MUST preserve its declared integer width, evaluation order, checked helper and lexical destination.

#### Scenario: A guard exits after earlier stores

- **WHEN** the checked guard takes its Break after one or more updates
- **THEN** the worker SHALL save the current scalar, skip all suffix effects and retire the counter without incrementing it.
- **AND** convergence SHALL observe that saved value rather than the previous epoch or the untaken suffix.

#### Scenario: An update fails before commit

- **WHEN** an update traps or cancellation wins before the transition
- **THEN** the worker SHALL NOT publish any intermediate local value, dispatch a new epoch or observe the final target.
- **AND** lexical and retained owners SHALL be released through their normal failure edges.

#### Scenario: A write authorization is substituted

- **WHEN** the guard, declaration, Store destination, width, ordered operands or private frame shape does not match the checked program
- **THEN** the implementation SHALL reject the write permission even if the packed selectors and edges are identical.
