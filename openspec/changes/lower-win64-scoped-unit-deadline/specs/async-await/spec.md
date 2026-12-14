## ADDED Requirements

### Requirement: Scoped Unit deadline handoff on Windows

An enabled Win64 compiler MUST admit the scoped local deadline only at its certified owner and report sites. Admission MUST use the existing activation and cancellation tree, not an alternate launcher or a captured external timer. The owner and activation MUST each retire exactly their own Arc lease.

#### Scenario: Parked activation and unrelated service

- **WHEN** the checked scene publishes its activation and the activation schedules a timer from its single prologue
- **THEN** both workers can retire while waiting, and cancelling the scene drains its activation without producing an effect or cancelling the unrelated root service.

#### Scenario: Stale scope or missing report

- **WHEN** an ordinary caller, stale callback permit, incorrect child capture order or wrong entry attempts to use the scoped route
- **THEN** admission fails without starting an unowned timer; a failed parent cannot strand its exclusive receiver or send a fake child.

#### Scenario: Genuine capacity rejection

- **WHEN** the scheduler admits a real failed handle before the activation body runs
- **THEN** that observation is still valid for handoff, and no Ready effect is manufactured.
