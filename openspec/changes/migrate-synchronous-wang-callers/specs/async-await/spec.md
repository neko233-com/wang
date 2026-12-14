## ADDED Requirements

### Requirement: Synchronous caller migration

Ordinary synchronous sample callers SHALL express their work using ordinary
functions, direct calls and explicit blocking joins. They SHALL preserve
evaluation order, cleanup, cancellation and hot state without acting as implicit
task producers.

#### Scenario: A direct call produces a value

- **WHEN** a value passes through two synchronous increments or a nested contextual identifier call
- **THEN** it yields the same integer without requiring a task or prefix wait

#### Scenario: The caller cancels before the next argument joins

- **WHEN** a worker cancels itself before joining a pending or already-terminal target
- **THEN** later arguments, the callee and later statements do not run, and the retained reference is released
- **AND** a live waiter on a cancelled target still receives false and continues

#### Scenario: The module is reloaded with an ordinary entry

- **WHEN** a compatible hotpatch archive with an ordinary entry replaces a running program
- **THEN** it sees the retained generation instead of its cold default
