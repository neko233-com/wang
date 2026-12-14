## ADDED Requirements

### Requirement: Each resumed VM step owns exactly one checked delivery

The threaded VM SHALL project the scheduler's result only into the matching
checked Join binding of the current step. A resumed step SHALL NOT retry a
synchronous await if the binding is absent, mismatched or already consumed.

#### Scenario: A later step can consume another result

- **WHEN** the first step suspends again, including on the same loop PC
- **THEN** the next step owns a new delivery and the previous result cannot be claimed twice

#### Scenario: Invalid internal consumer

- **WHEN** the checked binding is missing, its ID or operation disagrees with the plan, or the step tries to consume another await
- **THEN** a live waiter fails before further effects, without retrying Join, and drops its frame and target pins before terminal publication

#### Scenario: Ordinary calls stay synchronous

- **WHEN** an ordinary VM evaluates a synchronous await of a Task Join
- **THEN** the existing synchronous Join semantics apply without a resumed-step delivery
