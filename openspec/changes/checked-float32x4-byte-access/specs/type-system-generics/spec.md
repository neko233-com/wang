## ADDED Requirements

### Requirement: Checked binary32 vector byte access

Simd.LoadFloat32 and Simd.StoreFloat32 MUST operate on one unaligned little-endian 16-byte range in bytes. A load MUST return a value copy; a store MUST validate the entire range before mutation. A load directly followed by a store MUST preserve all binary32 words without scalar conversion.

#### Scenario: Exact lane bits

- **WHEN** an unaligned byte window contains four binary32 words including signed zero, a subnormal or a NaN payload
- **THEN** VM and native code copy the same exact words while leaving adjacent bytes unchanged.

#### Scenario: Invalid or unsupported access

- **WHEN** an access supplies an invalid offset/range, wrong value type, or an unsupported storage type
- **THEN** the operation fails before access or mutation, with no integer-vector or scalar fallback.
