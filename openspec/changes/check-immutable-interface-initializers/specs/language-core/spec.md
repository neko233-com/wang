## ADDED Requirements

### Requirement: Proven interface receivers during global initialization

A synchronous interface call on an immutable global with a checked class identity MUST contribute only the selected implementation to the required-global read check. This MUST NOT change runtime dispatch.

#### Scenario: Direct or aliased receiver reaches a later required value

- **WHEN** the receiver comes from a checked class constructor or a chain of earlier immutable globals and the selected implementation may read an uninitialized required global
- **THEN** the checker reports E_GLOBAL_INIT_ORDER at the initiating call with the reader and required declaration
- **AND** the existing receiver and argument checks still precede the implementation body

#### Scenario: Another implementation or a different binding has the same selector

- **WHEN** only a different implementation, an uncalled method or a skipped call would observe an unready global
- **THEN** this rule adds no such edge
- **AND** a name, a static interface alone or a mutable binding never proves a concrete receiver
