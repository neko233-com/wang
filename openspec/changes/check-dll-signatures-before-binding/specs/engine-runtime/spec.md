## ADDED Requirements

### Requirement: Admit borrowed callback inputs before dispatch

The C embedding host SHALL complete argument conversion before invoking its
registered callback. The raw dynamic-library slot rules do not replace this
value protocol.

#### Scenario: A conversion has no embedding representation

- **WHEN** any argument converts to the Unsupported classification
- **THEN** the host MUST report a runtime error without dispatching that callback

#### Scenario: A borrowed container is classified

- **WHEN** the callback argument maps to an opaque ARRAY or OBJ classification
- **THEN** conversion MUST preserve the classification without supplying private storage or a token
