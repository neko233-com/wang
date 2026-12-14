## ADDED Requirements

### Requirement: A direct external timer observer must consume its own checked timer

An external timer observer in the isolated typed dialect SHALL require a checked immutable producer, the precise argument read and one authorized direct start. The runtime MUST verify the actual timer identity once, independently of the worker's expected outcome. A matching single-slot layout alone SHALL NOT authorize a start.

#### Scenario: A ready observer is discarded at the end of main

- **WHEN** the last statement starts the proved Ready observer on a freshly bound valid timer and drops its handle
- **THEN** the root SHALL still drain that activation and its effects.
- **AND** this permission SHALL NOT authorize an earlier discard, a callback or an aliased timer.

#### Scenario: The root cancels an outstanding timer

- **WHEN** the timer is successfully cancelled and observed through its checked start
- **THEN** only the actual Cancelled terminal case SHALL satisfy the worker's assertion.
- **AND** neither a Failed terminal nor a second successful cancellation SHALL be accepted.

#### Scenario: A computed duration is out of range

- **WHEN** the checked duration helper yields an invalid delay
- **THEN** the duration helper SHALL run exactly once and the observer SHALL require a Failed outcome with the same timer's out-of-range code.
- **AND** an unrelated failed Task or an observer's own failure code SHALL NOT stand in for the timer.

#### Scenario: A proof is stale or replayed

- **WHEN** a producer, local read, start, helper, observer reference, terminal assertion or runtime receipt no longer matches
- **THEN** the implementation SHALL reject the unsupported path without fabricating a delivery or calling the observer synchronously.
