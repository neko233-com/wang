## ADDED Requirements

### Requirement: A locally produced timer and its receipts have one checked owner

The isolated typed dialect SHALL authorize a local timer only through a checked, once-evaluated start and its matching nominal Unit wait. Its activation SHALL retain the channel and payload until the worker and its owned timer drain. Exact direct start, Join, signal and Receive identities MUST be established independently of spelling, layout or expected results.

#### Scenario: The local deadline fires

- **WHEN** a checked activation with a valid int32 delay starts
- **THEN** the prefix and checked duration SHALL execute exactly once, and the actual Ready delivery SHALL report the retained payload once.
- **AND** the root SHALL consume that activation's observation only after its terminal Join.

#### Scenario: The duration is invalid at runtime

- **WHEN** the checked expression yields 60001 and the actual child timer fails
- **THEN** the worker SHALL observe Failed, report -1 once and retain the child failure in the activation result.
- **AND** the activation SHALL NOT be treated as cancelled or successfully completed.

#### Scenario: No observation was delivered

- **WHEN** an activation is rejected without entering the worker, or its authorized channel cannot provide its owned observation after Join
- **THEN** the private protocol SHALL fail without an indefinite receive, a synthesized value or a reused observation.
- **AND** unrelated channel behavior SHALL remain unchanged.

#### Scenario: The source or its checked route changes

- **WHEN** an operand, route, queue, receipt order, reference or conditional effect is unproved or stale
- **THEN** the implementation SHALL reject it before granting execution authority.
- **AND** no captured Task slot, alternate callback or inline fallback SHALL be inferred.
