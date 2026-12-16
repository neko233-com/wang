## ADDED Requirements

### Requirement: Bounded sequential local resource range

For an explicit checked u64 range on one asset, the local reader MUST
admit the exact selected root and page and verify the complete selected
shard within the caller's verify limit before returning a stream. It MUST
use the same held read-only file for sequential reads, return at most
64 KiB per call in a caller-supplied buffer, and never open a sibling shard.
A valid zero-length range MUST require no payload handle. Later transport
or read failures MUST NOT imply an atomic output transaction.

#### Scenario: Small consumer buffers

- GIVEN a valid range and an authorized whole-shard verify budget
- WHEN a consumer requests sequential chunks
- THEN the bytes match exactly the selected range without reopening or rehashing the shard

#### Scenario: Unverified payload

- GIVEN a selected shard over budget or with mismatched bytes outside the requested range
- WHEN the caller opens the stream
- THEN it returns an error without exposing a payload reader
