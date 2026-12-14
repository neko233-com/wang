## ADDED Requirements

### Requirement: Checked numeric binary32 endian fields

The opt-in binary_float package MUST read and write exactly four bytes in the requested endian order using checked binary32 bit conversion. An invalid window MUST fail before mutation. Existing binary64 and integer-only APIs keep their semantics.

#### Scenario: Unaligned binary32 field
- **WHEN** a caller reads or writes a valid unaligned four-byte window
- **THEN** it observes the stated byte order and only the field is written, preserving finite values, subnormals, infinities and signed zero

#### Scenario: Numeric and raw NaN are distinct
- **WHEN** a NaN field is round-tripped through a numeric binary32 API
- **THEN** it uses the positive quiet NaN bit pattern 0x7fc00000
- **AND** raw four-byte integer transport still preserves the original bits with no Math dependency

#### Scenario: Invalid window and module policy
- **WHEN** the four-byte field falls outside the buffer
- **THEN** a write MUST reject it before changing any byte
- **AND** importing the numeric package still requires Math policy while raw binary remains available without it.
