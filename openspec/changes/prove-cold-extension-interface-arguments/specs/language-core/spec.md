## MODIFIED Requirements

### Requirement: Direct helper interface arguments during global initialization

The checker MUST preserve a proven immutable global receiver for one direct synchronous helper call. Distinct parameter positions or concrete classes MUST NOT share incompatible readiness facts.

#### Scenario: Separate calls reach different methods through the same helper

- **WHEN** an ordinary direct helper takes an interface argument from a proven immutable class or interface global and calls a method on that unshadowed parameter
- **THEN** the checker follows only the checked implementation of the selected method for this argument position
- **AND** a reachable read of an unready required global reports E_GLOBAL_INIT_ORDER at the initiating call with the actual reader and required declaration

#### Scenario: An ordinary extension uses the direct call's checked operands

- **WHEN** an unannotated ordinary synchronous Wang extension resolves to a checked source function and the actual operand proves the matching interface formal
- **THEN** the checker uses the same proof as a direct call, with the extension receiver in formal zero followed by the explicit arguments in source order
- **AND** a premature read in those operands precedes a read through the selected implementation
- **AND** this extension rule adds no proof for annotated targets or otherwise unsupported inputs

#### Scenario: A binding or invocation does not prove the implementation

- **WHEN** the argument is mutable, hot, forwarded from another parameter or otherwise unproven, or a local hides the parameter
- **THEN** this rule infers no implementation from an earlier value, the interface name or another invocation
- **AND** existing argument checks, lexical reachability and runtime dispatch remain unchanged
