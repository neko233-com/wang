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

### Requirement: Publish one explicitly pinned partition revision add-only

The Windows x64 MSVC Rust API `publish_local_resource_partition_revision`
MUST independently admit the exact installed parent digest and canonical
candidate bytes against the caller's independent candidate digest in the same
namespace. It MUST hold the authenticated parent file through publication
under the existing local writer lease. Candidate rows, stable IDs and ordered
reserved intervals MUST match the parent; only the selected row's receipt and
root digests may change. The selected prior and candidate receipt/root metadata
and reserved asset bounds MUST be checked without opening any sibling or
scanning shard payloads.

#### Scenario: An explicit candidate does not select a current index

- GIVEN that the installed parent and selected metadata match their exact pins
- WHEN a caller publishes an admissible candidate for one selected partition
- THEN the API adds and reads back only the immutable digest-addressed candidate index and does not replace the parent
- AND reopening either version depends on the caller's exact pin; the API adds no activation, current pointer, CLI or crash/power-loss guarantee

#### Scenario: Refusal and exact candidate reuse

- GIVEN mismatched pins, an altered interval or sibling row, incompatible selected metadata, or a conflicting file at the candidate key
- WHEN the candidate is submitted
- THEN publication MUST refuse the candidate without replacing either immutable file
- AND an exact already-installed candidate MAY be reused with zero newly published bytes; failed final readback does not imply removal or recovery
