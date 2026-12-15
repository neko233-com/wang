## ADDED Requirements

### Requirement: Resolved sequence callbacks during global initialization

A reachable built-in sequence query with a direct checked synchronous Wang callback MUST include the callback in the existing required-global read analysis. The check MUST use the receiver type and the callback's resolved identity, not the text of a function name.

#### Scenario: A query can observe a later required value

- **WHEN** an array, List or ReadOnlyList query invokes a named predicate or transform that may reach an unready required global
- **THEN** Where, Map, Any, All, Count and First report E_GLOBAL_INIT_ORDER at the initiating query or enclosing initializer call, with the read and declaration locations

#### Scenario: Holding a callback is not a call

- **WHEN** a function is only referenced, a callback is not supplied, the query is statically skipped or the same name resolves to a different function
- **THEN** the checker does not add an invocation of the uncalled function
- **AND** queries after initialization keep their existing evaluation order
