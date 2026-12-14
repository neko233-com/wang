## ADDED Requirements

### Requirement: Two same-owner serial int32 observations

An opt-in checked Unit consumer SHALL use a distinct station, fresh child
authority and nominal match for each of the two unconditionally reached
starts. The first projection alone MUST NOT authorize the second launch.

#### Scenario: The first independent terminal is not Ready

- **WHEN** the first child has really failed or was independently cancelled and the match, middle region and argument complete normally without external cancellation
- **THEN** the certified AfterExhaustiveMatch edge may start its next child once, and the parent's final aggregate cannot be downgraded by later success

#### Scenario: The parent or the active computation stops

- **WHEN** the owner is cancelled before commit, a synchronous step fails, or the first delivery is not validly consumed once
- **THEN** no second child is published; prior effects are not replayed and only the old generation is retired
- **AND** cancellation after commit instead covers the actual next child and drains it

#### Scenario: A high slot survives while a low slot changes type

- **WHEN** a retained definition spans both cuts or an expired slot is reused for a different immutable bool or int32
- **THEN** carry preserves its original slot and value, kill and birth may overlap, and all predecessor reads precede a staged handoff without mutable writeback
- **AND** the eleventh distinct live definition at either cut is rejected at the offending use

#### Scenario: A cached site is detached from its source or a ticket is stale

- **WHEN** a call, match, use-to-definition edge, transfer or lease does not belong to the checked activation
- **THEN** it cannot authorize a new activation, consume a later result or release the current observer

#### Scenario: A pair does not form a closed serial path

- **WHEN** a second await is conditional, targets an alias, has a different module owner, lacks exhaustive coverage or is followed by an additional start
- **THEN** the front end rejects the source without synchronous fallback or an installed partial plan
