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

### Requirement: Empty global byte-buffer defaults

Before evaluating explicit initializers, native execution MUST provide each retained byte-buffer global a valid empty buffer just as the VM does. A later explicit initializer MUST replace the slot without invalidating an earlier retained reference or view of the default.

#### Scenario: Reading an empty buffer before and after another initializer

- **WHEN** an earlier initializer takes a view of a later byte-buffer slot and the later slot is then assigned a one-byte payload
- **THEN** the view retains length zero, the initialized slot exposes its one byte and a separate buffer without an initializer remains empty
- **AND** an optional lookup distinguishes a stored zero from the absence of an element

#### Scenario: A byte view is not a byte buffer

- **WHEN** a query attempts to read a required memview before its initializer completes
- **THEN** the empty byte-buffer default does not provide an implicit view or change the required-global diagnostic
