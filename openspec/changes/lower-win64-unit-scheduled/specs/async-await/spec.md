## ADDED Requirements

### Requirement: Authenticate the explicit signed Unit schedule and its discarded child

The Win64 backend SHALL authorize only the checked direct and parent-bound sites for this four-Task signed range. A private owner SHALL consume exactly one matching start without changing plain Task ownership.

#### Scenario: Explicit schedule

- **WHEN** the consumer executes four logical waits
- **THEN** it waits on right, right, left and left with the existing transactional int32 accumulator and reaches the fourth capture only after exhaustion

#### Scenario: Dormant child survives parent return

- **WHEN** the callback returns with its child parked
- **THEN** the context and worker thread retire, the parent stays incomplete, and the only active wait is on the selected operand
- **AND** cancelling the owner drains that child while the independent operand remains live and can complete normally

#### Scenario: Missing authority

- **WHEN** TLS initialization or identity fails, the callback or slot order differs, or an extra child attempts to register
- **THEN** no unauthorized child can run, and a failed TLS setup never invokes the parent body

#### Scenario: Real capacity failure

- **WHEN** a validly linked child receives a capacity rejection
- **THEN** its real failure aggregates into the parent without cancelling or consuming the borrowed operands
