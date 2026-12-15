## MODIFIED Requirements

### Requirement: Immutable packed local POD record arrays

An ordinary function MAY declare up to two explicit immutable outer-local tables of checked POD records, with one through eight rows each. Every table MUST have a separate contiguous payload whose base and stride honor the record's four- or eight-byte alignment. Initializers MUST produce the same nominal checked record in source order. Signed reads MUST check bounds before addressing and return a value copy.

#### Scenario: Alignment is a storage obligation
- **WHEN** a row uses eight-byte alignment directly or through a child
- **THEN** a VM or Win64 row uses independently verified eight-aligned storage with an exact 8- or 16-byte stride.
- **AND** a 3-word parent frame, frame reuse, or a failing index cannot change that alignment or write a row.

#### Scenario: Nested record stride and measured storage
- **WHEN** source, a checked archive and the default Windows native executable index two and eight nested 12-byte Point records
- **THEN** the shared plan reports row stride 12, alignment 4 and payloads 24 and 96, with the same results and evaluation order and no per-element allocation.

#### Scenario: Independent previous and current game tables
- **WHEN** two admitted tables coexist, even when both have the same nominal layout and extent
- **THEN** reads name their own declaration and neither a valid whole-row replacement through the separate checked var rule nor an ordinary nested call changes the other table's stored bytes or earlier value copies.

#### Scenario: Out of bounds and rejected operations
- **WHEN** a signed index is below zero or not below the fixed extent
- **THEN** the operation fails before a read, with no subsequent effect.
- **AND WHEN** code attempts a third table in one function, whole-array use, escape, a write through the immutable place, unsupported binding or a non-POD element
- **THEN** the checker rejects it rather than selecting general array storage.
