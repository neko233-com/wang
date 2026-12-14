## ADDED Requirements

### Requirement: Paired observers preserve nested failure and independent sibling drain

The isolated implementation SHALL admit one proved ordered pair from a private scoped callback to its unique root driver. Runtime ownership MUST stay with the linked scope and execution MUST NOT grant permission based solely on a channel value or a static expression identity.

#### Scenario: Branch fails while its sibling waits

- **WHEN** the ready parent launches the leaf, the driver releases its external target and the leaf panics
- **THEN** the branch SHALL fail without cancellation, the scope SHALL remain pending until the independent sibling drains normally, and the scope SHALL finally report failure.

#### Scenario: Only one observer was committed

- **WHEN** the first legal handle has been published and the second submission or transfer cannot commit
- **THEN** the first observation SHALL remain valid, the unavailable observation SHALL NOT be synthesized, and abort SHALL wake only the certified outstanding waits without pretending a normal gate signal occurred.

#### Scenario: Wrong entry, role or order

- **WHEN** another caller, stale site, different capacity, wrong operand, duplicate delivery, swapped release or unproved call attempts to use the pair
- **THEN** source, archive admission or private execution SHALL refuse the mismatched edge. A parameterless helper is not itself a launch capability.
