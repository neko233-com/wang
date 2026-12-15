## ADDED Requirements

### Requirement: Overlap-safe copy inside a checked packed write window

One named active `PackedWrite<float32>` MAY call `CopyWithin(dstStart, srcStart, count)` with three checked int32 operands in a synchronous frame. Both ranges refer to the same exclusive window. The call MUST preserve existing binary32 words under overlap, without allocating scratch, exposing storage or changing length or capacity.

#### Scenario: Validated ranges and eager arguments
- **WHEN** the three operands are supplied
- **THEN** they are evaluated once from left to right before validating the complete relative and backing logical ranges
- **AND** a range miss returns false without writing anything; already evaluated argument effects are retained
- **AND** zero count or equal starts succeed without accessing a payload word only after both ranges pass validation

#### Scenario: Stable in-place compaction
- **WHEN** both ranges fit and the destination is different from the source
- **THEN** the destination receives the source words as they were before the operation, preserving signed zero, subnormals and stored canonical NaN
- **AND** no word outside the destination changes, including when the source overlaps it or the receiver is an active nested write window

#### Scenario: The receiver remains a lexical write loan
- **WHEN** a read loan, inactive or suspended write loan, alias or general value attempts the operation
- **THEN** the checker refuses it instead of transferring, widening or retaining ownership
