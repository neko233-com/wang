## ADDED Requirements

### Requirement: Bounded Int32 SIMD prefix windows

Simd.LoadInt32Tail and Simd.StoreInt32Tail MUST use concrete bytes, int32 byte offset and int32 lane count in 0..4. Evaluate operands once in source order. Before payload access, prove the whole unaligned little-endian prefix fits the logical byte length. Loads return int32x4 with inactive lanes zeroed; stores touch only the prefix. Existing SIMD authority and scope remain.

#### Scenario: Zero or short signed words at a byte boundary

- **WHEN** an exact prefix has zero to four words and the checked offset is within the logical bytes
- **THEN** zero at logical end touches no payload, and a positive count reads or writes exactly that many raw two's-complement words, preserving prefix and suffix sentinels outside the window

#### Scenario: Rejected prefix has no partial write

- **WHEN** count is outside zero to four, an offset is invalid, or the full requested range exceeds logical length
- **THEN** the operation is rejected before reading any payload bytes or modifying any part of the destination, regardless of backing capacity
