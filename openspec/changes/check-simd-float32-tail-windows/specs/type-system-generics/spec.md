## ADDED Requirements

### Requirement: Checked binary32 vector prefix windows

`Simd.LoadFloat32Tail` and `Simd.StoreFloat32Tail` MUST evaluate their concrete operands once in source order. Offset is a byte offset, lane count is int32 in 0..4, and the whole requested little-endian prefix MUST fit the logical bytes length before any payload access. Loads fill unused lanes with positive zero, and stores do not touch bytes outside the requested prefix.

#### Scenario: Exact end and empty windows
- **WHEN** a requested prefix reaches logical byte end, or a zero-count request starts there
- **THEN** the request succeeds; a zero-width load returns four positive-zero words and neither zero-width operation accesses payload

#### Scenario: Unaligned raw values and a suffix canary
- **WHEN** a byte-granular prefix contains signed zero, a subnormal, infinity or a NaN payload
- **THEN** only active lane words are loaded or stored, bit-for-bit in source order, and the destination prefix and suffix outside the requested interval remain untouched

#### Scenario: Count or logical range failure
- **WHEN** a dynamic count is outside 0..4, or the requested prefix is not contained in logical length even if backing capacity would suffice
- **THEN** the operation fails without a partial store; a returning native reporter must not reach the payload access blocks

#### Scenario: True native full width and bounded partial width
- **WHEN** the default Win64 backend lowers a checked prefix operation
- **THEN** count 4 uses an actual packed 16-byte vector memory operation, and counts 1 through 3 use only their exact byte widths to build or read the packed register, with no speculative full-vector access
