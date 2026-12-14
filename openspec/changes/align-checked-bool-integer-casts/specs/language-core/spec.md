## ADDED Requirements

### Requirement: Explicit Boolean integer conversion

An explicit checked cast from `bool` to a fixed signed or unsigned integer MUST evaluate its operand once, map false to that type's zero and true to that type's one, and agree in VM and native execution. The compiler MUST NOT treat this as an implicit coercion, a floating conversion or an erased type assertion.

#### Scenario: A live true flag becomes an integer one
- **WHEN** an explicit checked cast converts a Boolean value to a signed or unsigned integer
- **THEN** both backends produce the appropriate integer type with bits 0 for false and 1 for true; the operand's effects occur once.

#### Scenario: Other type boundaries are unchanged
- **WHEN** code requests an implicit Boolean conversion or a Boolean-to-floating cast
- **THEN** the existing type checks still reject it.
