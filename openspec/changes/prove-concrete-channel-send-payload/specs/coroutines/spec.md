## ADDED Requirements

### Requirement: Preserve checked channel payload evidence

`Send`, `SendBlocking` and `TrySend` MUST reject a destination with an unresolved channel payload type and MUST NOT implicitly erase unresolved generic evidence into a concrete payload type while checking an operand. The program MUST fail checking before executing the send. A destination explicitly typed Channel<any> MUST retain its existing dynamic behavior.

#### Scenario: Checking unresolved producer arguments
- **WHEN** a channel producer argument contains an implicit unresolved generic conversion in the payload, its match arm, container, or nested helper argument
- **THEN** source checking and source archive loading reject the send with an actionable operand diagnostic.

#### Scenario: Existing checked producers
- **WHEN** a producer sends an already checked concrete value or contextually checked literal
- **THEN** the send obeys existing buffer, drain and closure rules without introducing a new representation.
