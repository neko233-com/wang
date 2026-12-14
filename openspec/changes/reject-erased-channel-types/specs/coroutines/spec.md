## ADDED Requirements

### Requirement: Invariant channel payload identity across erasure

Checking MUST reject restoring a typed Channel from an erased value, with diagnostic `E_CHANNEL_ERASURE`. A compatible structural view or ownership conversion MUST NOT recover the erased channel payload identity indirectly. Same typed aliases and one-way erasure remain valid.

#### Scenario: Erased cast

- **WHEN** an erased expression is cast to a channel or a structural type containing a channel
- **THEN** checking fails at the cast operand before execution or creating a package.

#### Scenario: Erased generic or wrapper

- **WHEN** implicit conversion from an unresolved generic value or a compatible erased wrapper would restore a typed channel payload
- **THEN** checking fails at the conversion operand.

#### Scenario: Valid typed transport

- **WHEN** an existing channel is passed as exactly the same typed Channel, including a nominal element type, or is erased to `any` without recovery
- **THEN** the channel is not copied or retagged, and existing typed aliases keep their behavior.
