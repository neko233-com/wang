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

The Windows x64 MSVC Rust API `publish_local_resource_partition_revision` MUST independently admit the exact installed parent digest and canonical candidate bytes against the caller's independent candidate digest in the same namespace.
It MUST hold the authenticated parent file through publication under the existing local writer lease.

#### Scenario: An explicit candidate does not select a current index

- GIVEN that the installed parent and selected metadata match their exact pins
- WHEN a caller publishes an admissible candidate for one selected partition
- THEN the API adds and reads back only the immutable digest-addressed candidate index and does not replace the parent
- AND reopening either version depends on the caller's exact pin; the API adds no activation, current pointer or crash/power-loss guarantee

#### Scenario: Refusal and exact candidate reuse

- GIVEN mismatched pins, an altered interval or sibling row, incompatible selected metadata, or a conflicting file at the candidate key
- WHEN the candidate is submitted
- THEN publication MUST refuse the candidate without replacing either immutable file
- AND an exact already-installed candidate MAY be reused with zero newly published bytes; failed final readback does not imply removal or recovery

#### Scenario: Remaining stated constraints

- **WHEN** this requirement is exercised
- **THEN** Candidate rows, stable IDs and ordered reserved intervals MUST match the parent; only the selected row's receipt and root digests may change.
- **AND** The selected prior and candidate receipt/root metadata and reserved asset bounds MUST be checked without opening any sibling or scanning shard payloads.
### Requirement: The CLI publishes only an externally prepared candidate

The Windows x64 MSVC `wang resource-partition-revision` command MUST require `--parent-sha256` and `--candidate-sha256` as independent lowercase SHA-256 pins and `--partition-id` as a lowercase 16-byte stable identifier, together with `--namespace`, `--store`, `--source-root` and `--candidate`.

#### Scenario: A release pipeline supplies the encoded candidate

- GIVEN that a caller has externally prepared the exact canonical candidate and retained both pins independently
- WHEN the command accepts the held file and the add-only publisher verifies publication
- THEN stdout contains one JSON result with the exact immutable key, candidate digest, parent digest, selected ID and logical index byte counts
- AND refusal emits no result on stdout; the command neither prepares a candidate nor activates one, adds no current pointer, and makes no crash/power-loss guarantee

#### Scenario: Remaining stated constraints

- **WHEN** this requirement is exercised
- **THEN** Input MUST be a bounded, ordinary uniquely linked direct candidate leaf opened without following reparse points in a held source directory physically disjoint from the store.
- **AND** The command MUST pass the exact candidate bytes to the existing add-only publisher.
### Requirement: Export a pinned candidate without opening a writer

The Windows x64 MSVC `wang resource-partition-candidate` command MUST require an exact installed parent SHA-256, a stable partition ID and an independent existing selected V2 receipt SHA-256, with one explicit store and namespace.

#### Scenario: Binary handoff after admission

- GIVEN that both independent pins and selected metadata are admitted and stdout is not a terminal
- WHEN the request succeeds
- THEN stdout holds only the bounded canonical candidate bytes with no extra text or newline, and the receiver can retain the digest of the received bytes
- AND invalid metadata or interactive output is refused before emitting bytes; a failed transport can leave partial output, which is not an accepted candidate
- AND the command does not open an output path, process assets, verify payload availability, or guarantee activation or crash/power-loss recovery

#### Scenario: Remaining stated constraints

- **WHEN** this requirement is exercised
- **THEN** It MUST hold the parent and catalog during verification, open only selected prior/replacement receipt and root metadata, enforce the selected reserved asset interval, and encode the canonical candidate by changing only that row's receipt and root pins.
- **AND** It MUST NOT acquire the writer, read siblings or payloads, install a candidate, or select an active index.
### Requirement: Select an installed index only in the caller's reader

The Rust `LocalPartitionSelection` MUST open an explicitly pinned installed
index at generation zero. An explicit `select_revision` MUST match the
reader's current generation and digest, require an independently authorized
distinct installed digest in the same held store and catalog, and verify the
selected prior and candidate receipt and root metadata and reserved bounds.
Only the selected row's two pins may differ. Siblings and payloads MUST NOT
be opened during selection.

#### Scenario: A failed selection preserves the reader's incumbent

- GIVEN a caller-owned reader with a previously selected index
- WHEN the caller supplies a stale token or the candidate fails admission
- THEN the reader retains its original selection and generation without disk changes
- AND an admitted candidate advances the generation by one only after verification; future reads still verify their requested payload independently
- AND this API does not imply CLI support, an on-disk current pointer, store-wide activation, durable rollback or downgrade protection
