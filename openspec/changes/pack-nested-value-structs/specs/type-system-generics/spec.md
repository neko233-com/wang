## ADDED Requirements

### Requirement: Bounded nested value structs

A value struct MAY embed other value structs up to sixteen levels and four total int32 or float32 leaves. Checked layout MUST preserve declaration order, four-byte alignment and inline offsets. Construction, selection, assignment and calls MUST copy by value. Cycles, unsupported field types and larger shapes MUST be rejected before execution.

#### Scenario: Packed embedded float record

- **WHEN** a value struct contains an inline two-float32 record followed by a float32
- **THEN** its size is 12, alignment is 4, field offsets are 0 and 8, and VM and native reads preserve the nested values independently of copies.

#### Scenario: Structural layout fingerprint

- **WHEN** the shape of a nested field changes without changing the outer size or offsets
- **THEN** the outer layout fingerprint changes while existing flat layout fingerprints remain unchanged.
