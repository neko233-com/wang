## ADDED Requirements

### Requirement: Update one explicitly selected pinned resource partition

The local partition updater MUST accept an independently admitted top index
and one exact stable partition ID. A bounded source plan MUST be nonempty,
fit the selected reserved inclusive interval, match the namespace and
respect the explicit shard cap before destination or asset I/O.

#### Scenario: An update while a sibling is unavailable

- GIVEN that the selected child is pinned and a different child is absent
- WHEN the caller prepares one updated selected child
- THEN only the selected pinned receipt and root are verified and its own unchanged shards may be reused
- AND the returned canonical index changes only the selected child pins

#### Scenario: Rejection before handoff

- GIVEN an invalid membership, wrong prior authority or failed child preparation or readback
- WHEN the caller attempts the update
- THEN no new index is handed off and no old immutable object is replaced
- AND the producer neither activates, repartitions, nor recovers a sibling
