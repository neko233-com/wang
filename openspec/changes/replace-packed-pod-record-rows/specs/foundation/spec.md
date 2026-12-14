## ADDED Requirements

### Requirement: Replace checked packed local rows by value

An explicit bounded synchronous packed local declared with `var` SHALL allow replacing a whole row only with a value of its exact nominal record type. A plain replacement SHALL evaluate the complete RHS, then the signed direct index once, check bounds and only then copy the row's checked words. Reads SHALL remain independent value copies; the place is neither an array value nor a reference.

#### Scenario: Replace one packed row without aliasing

- **WHEN** a three-word record replaces a valid element in a two-row packed local
- **THEN** VM and Cranelift change only that row without per-element object allocation, retaining the 12-byte stride and unaffected previous copies.

#### Scenario: Preserve the observable failure order

- **WHEN** RHS evaluation fails or a later signed index is invalid
- **THEN** no word is changed, a failing RHS never calls the index operand, and an invalid index is checked after exactly one RHS and one index evaluation.
