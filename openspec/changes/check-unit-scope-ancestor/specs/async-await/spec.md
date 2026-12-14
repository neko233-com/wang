## ADDED Requirements

### Requirement: An ancestor observation is not a typed suspension

The isolated implementation SHALL distinguish synchronous Join of a linked ancestor from typed await of that ancestor. A cycle MUST NOT be presented as a TaskOutcome variant or as a normal wake.

#### Scenario: The captured parent is not selected for suspension

- **WHEN** an admitted child awaits an independently completed Task and then joins its own draining parent synchronously
- **THEN** the selected wait SHALL deliver Ready, the explicit Join SHALL return false without blocking, and the original success effect SHALL run once before the scope completes.

#### Scenario: A proved ancestor is directly awaited

- **WHEN** the resolved await operand is the owner handle delivered through the exclusive self channel
- **THEN** checking SHALL report `E_ASYNC_ANCESTOR` at the await expression and reject the program before creating a typed continuation or registering a waiter.

#### Scenario: A live typed wait selects a cycle

- **WHEN** the current selected Task would wait on the running task or one of its draining ancestors
- **THEN** execution SHALL preserve cancellation priority, prevent waiter linkage and typed callback dispatch, retire the affected frame exactly once and leave unrelated targets untouched.

#### Scenario: A purported ancestor has ambiguous provenance

- **WHEN** a caller substitutes a handle, joins another slot, aliases a channel, adds another incoming edge or presents stale checked storage
- **THEN** the isolated implementation SHALL reject the unproved protocol and SHALL NOT invent ancestry or fall back to blocking evaluation.
