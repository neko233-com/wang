## ADDED Requirements

### Requirement: Bounded checked sequence of Task joins

The existing experimental launch SHALL run up to eight sequential checked top-level Task joins, using a single logical task, four guarded capture slots, and up to twelve initialized spill slots. Both executors SHALL use the current checked PC and execute only the instructions of that phase once.

#### Scenario: Three independently gated targets

- **WHEN** the first and second targets finish while the next target remains pending
- **THEN** each completed phase releases its worker before the next target is released and only its once-executed prefix is observable

#### Scenario: Cancelled delivery or partially initialized spill

- **WHEN** cancellation claims a dormant phase or an earlier phase fails before finishing its spill writes
- **THEN** only owned initialized captures and slots release, the task's one ticket drains after terminal publication and no later phase runs

#### Scenario: Invalid PC, unsupported await or capacity overflow

- **WHEN** the plan needs a ninth await, a thirteenth spill, an unsupported capture/placement, or a runtime resume inconsistent with its checked PC or initialized mask
- **THEN** the checker or runtime SHALL reject it without executing a fallback or delivering an invalid value
