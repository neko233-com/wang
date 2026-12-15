## MODIFIED Requirements

### Requirement: Immutable packed local POD record arrays

One explicit immutable outer-local array of a checked POD record, with one through eight rows, SHALL occupy the exact contiguous payload. The base and stride SHALL honor the record's four- or eight-byte alignment. Each initializer SHALL produce the same nominal checked record in source order. Signed reads SHALL check bounds before addressing and return a value copy.

#### Scenario: Alignment is a storage obligation
- **WHEN** a row uses eight-byte alignment directly or through a child
- **THEN** a VM or Win64 row uses independently verified eight-aligned storage with an exact 8- or 16-byte stride.
- **AND** a 3-word parent frame, frame reuse, or a failing index cannot change that alignment or write a row.

#### Scenario: Nested record stride and measured storage
- **WHEN** source, a checked archive and the default Windows native executable index two and eight nested 12-byte Point records
- **THEN** the shared plan reports row stride 12, alignment 4 and payloads 24 and 96, with the same results and evaluation order and no per-element allocation.

#### Scenario: Out of bounds and rejected operations
- **WHEN** a signed index is below zero or not below the fixed extent
- **THEN** the operation fails before a read, with no subsequent effect.
- **AND WHEN** code attempts whole-array use, escape, a write through the immutable place, unsupported binding or a non-POD element
- **THEN** the checker rejects it rather than selecting general array storage.

