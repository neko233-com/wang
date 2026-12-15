## ADDED Requirements

### Requirement: Grow an unexposed local byte owner

`Bytes.TryGrow(owner, length)` MUST require an unexposed `Bytes.New` owner and a checked int32 local or fitting integer literal. The owner and Boolean result MUST be top-level immutable local bindings in one ordinary synchronous non-generic free function. Growth MUST preserve the owner and prefix, zero the new bytes and release the old payload only after publication. It MUST NOT be a general operation on raw views.

#### Scenario: Grow between completed windows
- **WHEN** the checked writer or reader has returned without retaining a loan and the owner grows to a larger length
- **THEN** growth returns true and a later window sees the original binary prefix followed by zeroes.

#### Scenario: Equal or smaller request
- **WHEN** the requested length equals the current length or is smaller
- **THEN** equality returns true and a smaller request returns false, both without replacing or changing the payload.

#### Scenario: Reject a possible live view or other alias
- **WHEN** any reaching path has exposed the owner to a raw view, alias, conversion, field store or ordinary call
- **THEN** mandatory checking rejects growth even if that binding has left scope and optional ownership checking is off.

#### Scenario: Missing allocation or site proof
- **WHEN** the owner is not bound directly from the checked allocator, or the operation is nested, async or lacks its checked site
- **THEN** it is rejected without authorizing an unchecked resize.

#### Scenario: Recoverable reservation failure
- **WHEN** the underlying allocator reports a failed attempt to reserve replacement storage
- **THEN** the operation returns false before replacing the old data, length or capacity.
