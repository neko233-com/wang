## ADDED Requirements

### Requirement: Deliver a checked local deadline to one Unit continuation

The opt-in native backend SHALL run a checked root activation's deadline prefix once, create its linked timer on the existing worker and deliver one genuine terminal to its sole matching Unit await.

#### Scenario: Zero and positive durations

- **WHEN** a checked direct activation creates a zero or positive timer
- **THEN** the sole continuation receives Ready and its source effect arrives before the corresponding root receipt
- **AND** the owner is released exactly once before terminal publication

#### Scenario: Rejected duration

- **WHEN** the linked timer is rejected as out of range
- **THEN** the Unit continuation receives Failed and the activation aggregates failure after its source effect
- **AND** no Boolean or release-only value substitutes for a terminal

#### Scenario: No effect was published

- **WHEN** an already joined activation did not reach its sole signal send
- **THEN** the certified root receipt fails without blocking or fabricating a value, and ordinary channels are unchanged

#### Scenario: Cancellation during a local wait

- **WHEN** an activation is cancelled while dormant
- **THEN** its linked timer drains and the frame is released without a post-wait effect
- **AND** an unrelated timer remains under independent ownership

#### Scenario: Reject wrong authority

- **WHEN** a scoped invocation, malformed site or wrong control attempts to use the private start
- **THEN** no unauthorized user body is invoked
