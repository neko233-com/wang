## ADDED Requirements

### Requirement: Authenticate one owned observer across both native parent entry modes

The gated Win64 implementation SHALL use a single tagged handoff descriptor and check the role map, token mode, bound observation and child width against the certified entry. It SHALL NOT detach the observer or retain its Arc after settlement.

#### Scenario: Scoped and token-bound cancellation

- **WHEN** the checked bound observer is parked and its parent or the parent's token is cancelled
- **THEN** the linked observer drains without cancelling the external dependency, and the token-bound parent does not acquire a caller edge

#### Scenario: Dispatch or worker installation failure

- **WHEN** context allocation, thread creation or TLS installation fails
- **THEN** the parent has zero net retained owners, no unproved body runs and the receiver cannot block on the missing handoff

#### Scenario: Rejected or admitted child

- **WHEN** a child width, capture identity or private role is invalid, or the scheduler reaches capacity
- **THEN** invalid registration cannot transfer ownership, whereas capacity exhaustion publishes one Failed handle and releases its observer once

#### Scenario: Preserve inline handoff

- **WHEN** the certified parent has no Arc or token and directly sends the start expression
- **THEN** its three roles keep the existing order of evaluation and cannot be confused with an owned or tokenized handoff
