## ADDED Requirements

### Requirement: Single rounding for integer literals in a binary32 context

An integer literal already resolved to float32 MUST round its exact signed integer to IEEE binary32, nearest with ties to even, before widening to any execution carrier. This rule applies to scalar slots and to each `Simd.Float32x4` argument. A value actually stored as float64 MUST retain binary64 semantics when later cast to float32.

#### Scenario: Opposite sides of consecutive ties
- **WHEN** 9007199791611905 and 9007200865353727 initialize float32 slots or lanes
- **THEN** both yield bits `0x5a000001`, as for a direct int64 conversion. The exact halfway literals 9007199791611904 and 9007200865353728 yield `0x5a000000` and `0x5a000002`.

#### Scenario: Explicitly retaining the intermediate
- **WHEN** the same two non-tie integers initialize float64 slots before an explicit cast to float32
- **THEN** the wider slots have rounded to the halfway values, so the casts yield `0x5a000000` and `0x5a000002`.

#### Scenario: No extra integer contexts
- **WHEN** the positive literal 9223372036854775808 is used directly as a float32 lane without a uint64 context
- **THEN** the checker still rejects the magnitude with `E_INT_LITERAL_RANGE` before execution.
