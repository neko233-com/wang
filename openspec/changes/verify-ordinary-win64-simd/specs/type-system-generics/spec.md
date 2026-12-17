## ADDED Requirements

### Requirement: Checked full SIMD byte-window operand provenance

Full typed SIMD byte windows SHALL validate a concrete bytes operand and
an integer offset in the checked int32 slot. They MUST NOT convert an
erased argument into a native buffer or truncate a wider physical offset
before whole-window validation. Normal contextual literal checking and
lossless widening to int32 SHALL remain legal.

#### Scenario: Concrete ordinary input

- **WHEN** a full window uses a checked byte buffer and a valid signed byte offset, including a losslessly widened integer
- **THEN** source VM and native execute the same complete unaligned window before observing the value or writing any bytes

#### Scenario: Unknown operand or invalid checked window

- **WHEN** an erased operand is passed as a full-window buffer or offset, or a checked runtime offset does not fit the logical operation
- **THEN** refuse before payload access, without writing a partial prefix
- **AND** the existing signed and binary32 tail, raw transport, checked layout and explicit arithmetic contracts remain unchanged
