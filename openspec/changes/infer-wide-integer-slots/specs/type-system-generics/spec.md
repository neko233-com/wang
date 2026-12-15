## ADDED Requirements

### Requirement: Full-width unsigned literals in a checked scalar slot

A direct checked scalar generic call MUST accept an integer literal from 2^63 through 2^64−1 when an already-typed uint64 operand binds the same type-parameter ordinal, regardless of position. The call MUST preserve source evaluation order and the qualified declaration and ordered type tuple. Without that anchor the checker MUST report E_INT_LITERAL_RANGE at the magnitude rather than infer uint64.

#### Scenario: Opposite operand positions reuse the same instance
- **GIVEN** an ordinary checked integer addition template and an unsigned 64-bit operand equal to one
- **WHEN** the maximum uint64 literal is passed on either side of that operand
- **THEN** both expressions use the same unsigned 64-bit instance and produce zero.

#### Scenario: Declaration and slot boundaries remain distinct
- **WHEN** two imported declarations share a name, or a two-slot template binds the same concrete types in opposite declaration orders
- **THEN** the checked call targets remain distinct, and ordinary arguments execute once in source order.

#### Scenario: An unanchored magnitude remains invalid
- **WHEN** only a result annotation, another slot, a fixed parameter, a previous call or a narrower or signed operand suggests a width for that magnitude
- **THEN** the call is rejected at the literal. Conflicting already-typed arguments remain invalid even with a valid uint64 anchor.
