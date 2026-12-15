## ADDED Requirements

### Requirement: Fresh literal interface arguments during cold initialization

For a proven direct synchronous call reached during cold initialization, the checker MUST track an immediate complete class literal with checked scalar literal fields when it is coerced to an interface explicitly implemented by that class. The identity belongs only to that operand and invocation. Normal argument reads precede method readiness checks.

#### Scenario: The selected implementation reads a later required global

- **WHEN** a direct initializer helper invokes an interface method on the proven formal before a required global used by that implementation has initialized
- **THEN** the checker reports `E_GLOBAL_INIT_ORDER` at the initiating call, with the actual reader and declaration locations.

#### Scenario: The argument does not observe the later global

- **WHEN** arguments and the actual reachable implementation only read ready values, or a branch or lexical shadow prevents the method read
- **THEN** the checker does not infer another implementation or change normal runtime dispatch.

#### Scenario: No immediate literal-construction proof

- **WHEN** an operand is opaque, forwarded, not an immediate checked constructor, or has a generic, annotated or resource-bearing construction
- **THEN** this rule adds no receiver evidence and retains previous checks.
