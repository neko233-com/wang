## MODIFIED Requirements

### Requirement: Checked fixed-length inline array fields

A value struct MAY contain immutable [T; N] fields of int32, uint32, float32, uint64 or a nominal POD record. The padded payload MUST fit 16 bytes and N MUST be 1 through 4. Construction MUST require an exact-length literal, evaluating elements once left to right. In-range literal indices MUST project the full aligned element by value without a heap array fallback.

#### Scenario: Compact grouped coordinates

- **WHEN** a value struct declares xy: [float32; 2] followed by z: float32
- **THEN** its alignment is 4, size is 12, and the inline xy occupies the first eight bytes. The VM and native code preserve by-value copy and scalar projection.

#### Scenario: Same width is not a type proof

- **WHEN** a field expects a POD record but the supplied element has a different declaration, or a local owner record is used as an element
- **THEN** the checker rejects it, even if the names, sizes or structural fingerprints agree.

#### Scenario: Whole element projection

- **WHEN** an array contains two eight-byte records or two uint64 values
- **THEN** the second value occupies its own two-word interval, the receiver is evaluated once, and a projection preserves both words, including bit 63.

#### Scenario: Checked runtime lane

- **WHEN** an otherwise admitted POD inline field is read with a nonliteral index of exact type int32
- **THEN** the receiver and index are each evaluated once, receiver first, and the existing fixed extent is checked before the element is projected by value. A runtime index outside 0 through N-1 follows the checked packed-record array index failure. This does not create a heap array, storage reference or writable field.

#### Scenario: Invalid fixed storage or read

- **WHEN** a fixed array field has an incorrect initializer count or type, is used as a whole first-class value, uses an out-of-range literal, or has a nonliteral index not of exact type int32
- **THEN** source checking rejects the use before execution; dynamic array semantics do not substitute for fixed fields.
