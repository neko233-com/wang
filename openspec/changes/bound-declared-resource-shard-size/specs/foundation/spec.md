## ADDED Requirements

### Requirement: Explicit producer shard byte limit

The local resource producer MUST accept an optional exact positive decimal
u64 limit, or a typed nonzero u64 from Rust. After bounded plan admission,
it MUST compare that limit with each checked declared shard length before
opening the store or any source asset. It MUST NOT split or rename groups
and MUST preserve default behavior and output format when no limit is given.

#### Scenario: Aggregate larger than limit

- GIVEN every group is individually at or below the limit
- WHEN their aggregate exceeds the limit
- THEN grouping and ordinary preparation are unchanged

#### Scenario: Oversized individual group

- GIVEN a valid plan with a group one byte above the limit
- WHEN the producer admits the plan
- THEN the command refuses with the group ID, actual bytes and limit
- AND it opens no store, writer, retained payload or source asset
