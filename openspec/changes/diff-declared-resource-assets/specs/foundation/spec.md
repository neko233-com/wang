## ADDED Requirements

### Requirement: Declaration-based incremental resource invalidation

For two admitted descriptors in the same resource namespace, the delta
MUST report adds, removals and changes by stable asset ID in ascending
order, with exact declared fingerprints and stable group-relative
locations. A pure placement change MUST be distinguishable from content
or availability invalidation. Changing a shard digest or ordinal alone
MUST NOT invalidate its unchanged assets. The merge MUST use bounded
cursor state without a new whole-asset index or a materialized result.

#### Scenario: Growth before an unchanged peer

- GIVEN one early asset grows by 1 byte and its next peer is byte-identical
- WHEN the admitted descriptors are compared
- THEN the earlier asset reports content change and the same-content peer reports only relocation
- AND an independent unchanged asset or partition is not invalidated

#### Scenario: Different authority

- GIVEN two otherwise valid descriptors in different namespaces
- WHEN the caller requests a delta
- THEN it refuses before iteration
