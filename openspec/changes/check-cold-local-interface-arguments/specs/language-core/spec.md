## ADDED Requirements

### Requirement: Passing tracked local interfaces during cold initialization

At a reachable checked statement-expression call to an ordinary synchronous Wang function with one interface parameter, cold global read analysis MUST follow each class from a proved closed set for the exact local argument. It MUST preserve normal operand and initialization order. This rule adds no proof for open candidates, inherited formals, or unproved call sites.

#### Scenario: Follow the possible implementations through one helper
- **WHEN** the direct call has one bare checked local argument with the exact formal interface type, a dominating ordinary declaration and a nonempty closed set of implementing classes
- **THEN** the checker examines one invocation context for each class while preserving the existing callee's lexical binding and read rules
- **AND** a possible early read of a required global reports `E_GLOBAL_INIT_ORDER` at the initiating call, retaining the reader and declaration notes

#### Scenario: Keep only definitions that reach this call
- **WHEN** an assignment is in a proven empty loop, occurs on a returning path that cannot reach the call, or belongs to a different same-name declaration
- **THEN** the assignment does not affect the argument at this call
- **AND** the newly declared name does not hide the outer declaration inside the new binding's initializer

#### Scenario: Do not widen unrelated call shapes
- **WHEN** the argument's declaration or exact interface implementations are not proved, the only known identity is an inherited formal, or the operation needs a special, generic, external, asynchronous or multi-argument call
- **THEN** this rule adds no invocation proof and leaves existing checking in place
