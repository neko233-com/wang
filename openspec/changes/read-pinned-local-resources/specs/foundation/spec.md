## ADDED Requirements

### Requirement: Explicit pinned local resource range

The Win64 resource-read command MUST use a caller-pinned exact V2 receipt
for the requested resource namespace and MUST resolve the asset through its
exact digest-bound catalog. It MUST NOT consult an active pointer, create any
store object or acquire writer custody. Returned bytes MUST be bounded and
MUST NOT be output before complete verification of the touched payload.

#### Scenario: Range in a later physical shard

- GIVEN an explicit receipt and a resource in one later shard
- WHEN the range fits the declared asset and explicit verification budget
- THEN only its physical shard is opened, fully verified and read on the same held no-follow handle

#### Scenario: Budget or integrity rejection

- GIVEN an out-of-range request, an insufficient whole-shard budget, or altered selected bytes
- WHEN the client requests an asset range
- THEN rejection yields no output bytes and changes no store file
