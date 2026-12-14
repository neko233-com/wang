## ADDED Requirements

### Requirement: Checked fixed-length inline array fields

A value struct MAY contain immutable [int32; N] or [float32; N] fields for N from one to four, within its four-word payload. Constructors MUST require an exact-length literal; elements MUST be evaluated once left to right. Literal index projection MUST read the checked lane without any heap array fallback.

#### Scenario: Compact grouped coordinates

- **WHEN** a value struct declares xy: [float32; 2] followed by z: float32
- **THEN** its alignment is 4, size is 12, and the inline xy occupies the first eight bytes. The VM and native code preserve by-value copy and scalar projection.

#### Scenario: Invalid fixed storage or read

- **WHEN** a fixed array field is initialized from an incorrect element count or type, used as a whole first-class value, or read with a nonliteral/out-of-range index
- **THEN** source checking rejects the use before execution; dynamic array semantics do not substitute for fixed fields.
