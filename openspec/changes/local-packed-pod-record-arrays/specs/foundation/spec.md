## ADDED Requirements

### Requirement: Immutable packed local POD record arrays

One explicit immutable outer-local array of a supported value record and a count from one through eight SHALL occupy exact contiguous checked row payload, not a generic array of boxed values. Every initializer SHALL produce the same nominal checked record and evaluate in source order. Direct signed reads SHALL check bounds before addressing and return a value copy.

#### Scenario: Nested record stride and measured storage
- **WHEN** source, a checked archive and the default Windows native executable construct and index local arrays of two and eight nested 12-byte Point records
- **THEN** the shared plan reports row stride 12, alignment 4 and payloads 24 and 96, with the same element results and evaluation order and no per-element allocation.

#### Scenario: Out of bounds and rejected operations
- **WHEN** a signed index is below zero or not below the fixed extent
- **THEN** the operation fails before a read, with no subsequent effect.
- **AND WHEN** code attempts a whole-array use, escape, write, unsupported element or unsupported binding context
- **THEN** the checker rejects it rather than choosing general array storage.
