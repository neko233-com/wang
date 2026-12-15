## ADDED Requirements

### Requirement: One signed exclusive range in the shared native graph

Default self-linked Win64 builds with plugins off SHALL consume one admitted call-free signed int64 exclusive range from the verified scalar graph. Bounds SHALL be captured once in checked order. The native cancellation check SHALL run only on the accepted iteration edge, with the existing typed stop return. The checked latch SHALL advance the hidden cursor once. Range bodies outside this slice, including in test mode, SHALL use existing lowering before emission.

#### Scenario: A signed range has an accepted and an exhausted edge

- **WHEN** the checked range compares its cursor to its captured signed limit
- **THEN** only the true edge checks existing cancellation before executing the body
- **AND** exhaustion exits without polling or advancing.

#### Scenario: A checked lexical transfer uses the correct target

- **WHEN** an admitted range body continues or breaks
- **THEN** continue goes through the single incrementing latch, whereas break goes straight to the exit without an increment.

#### Scenario: A loop is not in the native range slice

- **WHEN** the graph needs a nested loop, while, a call, recoverable arithmetic or another unsupported shape or mode
- **THEN** the native compiler chooses the prior path before emitting graph instructions.
