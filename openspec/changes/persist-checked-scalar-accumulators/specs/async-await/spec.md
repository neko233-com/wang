## ADDED Requirements

### Requirement: One checked scalar accumulator may survive a counted suspension

A checked counted resumable range MAY update one inferred, fixed-type scalar var declared in its enclosing initializer step. Only a checked local place for the active, unshadowed owner SHALL be writable. Each completed step SHALL preserve its actual Store result on repeat and guarded convergence, without creating an additional owned frame or ticket.

#### Scenario: A guarded exit skips later stores

- **WHEN** the iteration updates the checked local and subsequently leaves through its direct guarded break
- **THEN** the outer convergence SHALL observe those completed stores but none of the skipped statements, retaining normal checked scalar width and ordering.

#### Scenario: Cancellation or a store fault wins

- **WHEN** the step's scalar store faults or inherited cancellation prevents the next delivery
- **THEN** that next stage SHALL not execute, and existing Arc/ticket cleanup SHALL still complete.

#### Scenario: A different destination or alias is requested

- **WHEN** the local is shadowed or the destination is nonlocal, owned, non-scalar or a second mutable spill
- **THEN** ordinary checking SHALL reject it before execution.
