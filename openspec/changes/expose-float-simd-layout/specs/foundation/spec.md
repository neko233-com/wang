## ADDED Requirements

### Requirement: SIMD layout introspection separates lane type from data shape

The logical layout query MUST report the real size and alignment of both SIMD128 types, element type, lane count and lane byte offsets. Equal size, alignment and layout fingerprint MUST NOT replace type identity or imply a public ABI.

#### Scenario: Query float and integer Vector128 payloads

- **WHEN** a source-only query inspects `int32x4` and `float32x4`
- **THEN** both report 16 bytes, 16-byte alignment, and offsets 0/4/8/12 with different type IDs and element types
- **AND** the query does not run the loaded program
