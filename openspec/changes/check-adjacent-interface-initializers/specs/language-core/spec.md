## ADDED Requirements

### Requirement: Adjacent mutable interface dispatch during cold initialization

The checker MUST use a proven adjacent global store for the first direct helper reached after a passive cold prefix. It MUST NOT reuse that mutable receiver identity for another expression or invocation.

#### Scenario: The stored class selects a premature reader

- **WHEN** the first non-passive initializer directly invokes an ordinary zero-argument synchronous helper whose entire checked body assigns a fresh literal-field class to a non-hot mutable interface global and returns a method call on that exact slot with only literal arguments
- **THEN** after checking the receiver read, the checker follows that class’s explicitly implemented selector for this root alone
- **AND** a premature required-global read reports E_GLOBAL_INIT_ORDER at the initiating call with the actual reader and declaration, not another implementation

#### Scenario: Adjacency or cold isolation is not established

- **WHEN** an earlier initializer can invoke code, a hot slot intervenes, the receiver and store have different checked identities, or the call is skipped or not in the exact straight-line shape
- **THEN** this rule supplies no implementation and preserves the existing readiness checks
