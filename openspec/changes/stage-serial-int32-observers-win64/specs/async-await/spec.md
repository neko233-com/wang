## ADDED Requirements

### Requirement: Private Win64 signed serial delivery
A v1 two-site Win64 caller SHALL keep one continuation ticket and consume
only the current authenticated terminal delivery. It SHALL use independent
scratch words until successful transfer under the cancellation gate; neither
an obsolete lease nor a second acknowledgement may mutate the current ticket.

#### Scenario: First aggregate survives the second delivery
- **WHEN** the first real signed child fails or is independently cancelled and the middle block finishes normally
- **THEN** the second child may run and the parent retains the strongest real aggregate

#### Scenario: Carry and simultaneous slot replacement
- **WHEN** two ten-word layouts overlap and a dead slot changes type
- **THEN** the old words remain readable until commit, carried values are identical and fresh words are checked against the new types

#### Scenario: Stale lease or invalid transition
- **WHEN** a previous invocation token is presented on a current frame or a carried scalar changes
- **THEN** that request cannot authorize a new transition or release a new observer

#### Scenario: External cancellation around commit
- **WHEN** the parent is cancelled immediately before or after committing the second child
- **THEN** either only the old generation is retired or the real new child is cancelled and drained, with each observer pin returned once
