## ADDED Requirements

### Requirement: Three-site captured Unit routes

The isolated compiler SHALL bind three sequential captured Unit waits to the checked slot sequence 0,1,2 or 0,1,0 according to the capture types. It MUST authenticate every site, its projection IDs, checked edges, spill prefixes and ownership before registration and recheck the same source rules on cold load.

#### Scenario: Re-observation of the first captured Task

- **WHEN** the third suspension reuses slot zero after a successful second transfer
- **THEN** it SHALL consume only a new third-site delivery; an earlier, duplicate or incorrectly bound delivery MUST NOT execute the body.

#### Scenario: Second transfer fails before or after commit

- **WHEN** a checked arithmetic helper fails on either side of the second transfer
- **THEN** cleanup SHALL distinguish local and committed owners, release each once, and publish failure only after cleanup without evaluating any remaining operand or registering another dependency.

#### Scenario: Three separate parked targets

- **WHEN** an observer parks in sequence on three external gates
- **THEN** the waits SHALL occupy no extra waiting worker, and cancelling at PC3 MUST suppress its body even after the target is released.

### Requirement: Direct synchronous driver owned by main

A three-site Unit start outside main SHALL be admitted only as a single root immutable binding in a private synchronous entry-module driver, reached exclusively by checked direct statements in main. The driver MUST NOT be a new scheduler root, an indirect task target or an independently callable host entry.

#### Scenario: Direct driver call in a range loop

- **WHEN** main invokes the driver once per iteration and once more after the loop
- **THEN** each invocation SHALL remain synchronous, each worker start SHALL be queued exactly once, and main SHALL retain the drain obligation.

#### Scenario: Unauthorized caller

- **WHEN** a caller invokes or aliases main, references the driver from another function, uses it as a task callback, or invokes it without its certified call ID
- **THEN** the relevant checker or runtime entry SHALL reject it before executing the driver or admitting any worker.
