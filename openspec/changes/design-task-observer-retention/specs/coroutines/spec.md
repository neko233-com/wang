## ADDED Requirements

### Requirement: R-Task-Observation-Ownership — Retained Task observers [planned]

A retained typed observer MUST preserve the same immutable Task terminal result regardless of later cleanup or cancellation. Dropping the final observer MUST NOT cancel, detach or suppress already admitted work. Existing Task status and cancellation methods remain the observation surface.

#### Scenario: An alias outlives the creating scope

- **GIVEN** a checked ordinary helper passes or returns a Task alias
- **WHEN** that helper exits and the caller joins the alias or attempts a late cancel
- **THEN** both Windows source VM and default self-linked PE observe the same stable success, cancellation or failure, and late cancel does not rewrite that result.

#### Scenario: No observer is not no work

- **GIVEN** ordinary task or deadline work has been admitted
- **WHEN** the program drops its last visible Task value while work or notification cleanup remains pending
- **THEN** the producer and scope retain ownership until cleanup, and the proper root or parent drain still waits.

### Requirement: R-Task-Private-Retirement — Exact retirement and reuse [planned]

An admitted or observable Task record MUST be eligible for reclamation only after immutable publication, last observer, final active producer, last temporary pin and unlinking. Identity lookup MUST NOT itself keep terminal history alive. Final release MUST retire without requiring another admission, and a later allocation MUST NOT validate an older non-owning admission.

#### Scenario: A controlled empty slot is reused

- **GIVEN** a private fixture holds an observer, producer or observation pin on the original task
- **WHEN** controlled releases drain all interests and deliberately reuse the now-empty slot
- **THEN** the old admission is absent and the new Task retains its independent state in both Windows runtimes.

#### Scenario: History grows while active and retained sets remain fixed

- **GIVEN** ordinary completed tasks are generated sequentially while preserving only a fixed set of aliases
- **WHEN** the active work drains and the final retained aliases are later released
- **THEN** record and index counters reflect only the retained set and reach zero after its last release, rather than growing with historical submissions.

### Requirement: R-Task-Checked-Carriers — Ownership coverage before activation [planned]

Reclamation MUST NOT be active while any allowed Task carrier may bypass observer or pin accounting. The checker MUST reject unproved escape and transfer paths before either reclaiming Windows backend runs.

#### Scenario: An unsupported carrier is rejected

- **GIVEN** a source program attempts an unproved erased, nested-storage, dynamic, persisted or foreign Task transfer
- **WHEN** the program uses the reclaiming Task implementation
- **THEN** checking rejects it without constructing a Task value in the unproved carrier or starting work on its behalf.