## ADDED Requirements

### Requirement: Cold initialization of dynamic globals

A global whose own checked type is `any` MUST have an explicit initializer. It MUST NOT be treated as ready until its initializer finishes. The ordinary cold readiness and reachability rules apply; the contents of a dynamic value do not create a new static call edge.

#### Scenario: No implicit dynamic value
- **WHEN** a top-level `let`, `val`, `var` or `hot var` of type `any` omits its initial value
- **THEN** the checker reports `E_GLOBAL_INIT_REQUIRED` at the declaration, even if it is unused or written later

#### Scenario: Reading the same slot or a later dynamic slot
- **WHEN** an initializer reads such a slot directly or through a resolved synchronous call before it is ready
- **THEN** the checker reports `E_GLOBAL_INIT_ORDER` at the triggering read or call and identifies the declaration and, for an indirect read, the actual reader

#### Scenario: An explicit zero is a value
- **WHEN** a later initializer uses an earlier dynamic slot holding zero, or reads a valid empty collection of dynamic elements
- **THEN** the checker accepts those dependencies and does not treat a skipped branch or a shadowing local as a read of a later global
