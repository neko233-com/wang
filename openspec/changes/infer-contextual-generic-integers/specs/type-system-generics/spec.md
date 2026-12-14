## ADDED Requirements

### Requirement: Contextual integer literals in checked scalar generic slots

A checked scalar generic slot MUST type a provisional integer literal using an exact concrete integer operand bound to that same slot, regardless of position. Checking MUST enforce that width and signedness before specialization. Already-typed operands still MUST match exactly. Literals without a concrete operand in their own slot MUST retain prior defaults; expected result types provide no inference.

#### Scenario: Typed input anchors a literal in either argument position
- **GIVEN** a checked addition template and a concrete `int8` operand of value 127
- **WHEN** adding the provisional literal `1` in either argument position
- **THEN** source, rechecked archive and default native builds produce -128 using the same concrete type

#### Scenario: Reject out-of-range and typed mismatched operands
- **WHEN** passing `128` to an anchored `int8` slot, a negative literal to an anchored unsigned slot, or an already-typed operand of a different integer width or signedness
- **THEN** checking rejects the call without generating a concrete fallback
