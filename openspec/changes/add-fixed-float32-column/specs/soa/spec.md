## ADDED Requirements

### Requirement: Fixed contiguous binary32 payload column
`soa.float32_column(rows)` MUST use an owned zero-initialized buffer of exactly four payload bytes per row. `get_bits/set_bits` MUST round-trip all uint32 bit patterns as little-endian bytes, including NaN payloads, without numeric conversion. Invalid rows, shape or backing size MUST be rejected before mutation. Existing int32 tables and array ABI MUST be unchanged.

#### Scenario: A million rows
- **WHEN** a column has 1,000,000 rows
- **THEN** the data length is exactly 4,000,000 payload bytes; separate headers are not part of the payload.

#### Scenario: Binary32 patterns and range
- **WHEN** a caller writes a NaN bit pattern or signed zero
- **THEN** the exact bits are returned. A bad row is rejected and cannot modify existing bytes.
