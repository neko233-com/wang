## ADDED Requirements

### Requirement: Checked numeric binary64 fields

The opt-in `binary_float` package MUST read or write eight-byte binary64 numeric values in explicit little or big endian. It MUST reject an invalid buffer window before mutation. Numeric values MUST preserve finite values, infinities and signed zero, and canonicalize NaN to the positive quiet binary64 value.

#### Scenario: Unaligned field and retained boundary bytes
- **WHEN** a reader or writer targets a valid unaligned eight-byte field
- **THEN** it uses the chosen byte order and leaves all bytes beyond the field unchanged.

#### Scenario: Numeric and exact transport are distinct
- **WHEN** a caller reads and writes a NaN
- **THEN** the numeric result uses the canonical value, while the existing raw uint64 operations preserve all bits.

#### Scenario: Math policy is opt-in
- **WHEN** Math is denied but raw binary access remains allowed
- **THEN** integer-only programs can still use `binary`, and importing `binary_float` fails with a capability diagnostic.
