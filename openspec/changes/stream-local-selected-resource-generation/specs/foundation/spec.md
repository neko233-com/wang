## ADDED Requirements

### Requirement: Generation-bound selected resource streaming

The process-local reader MUST reject stale selection tokens and overflowing ranges before opening metadata.
A stream MUST route only through the current admitted index using the already held root and catalog; only the selected child, page and shard may be read.
The authorized whole-shard verification budget MUST be enforced before any payload open.

#### Scenario: A reader switches selection during consumer work

- GIVEN an already verified stream under A and a successful switch to B
- WHEN the consumer continues A and opens another stream with B's token
- THEN the streams read their own verified bytes, and an A token cannot make a new open

#### Scenario: Selected payload exceeds budget

- GIVEN an explicitly selected child with a shard over the verify limit
- WHEN the consumer opens a stream against the correct generation
- THEN it fails before opening that shard and leaves the selection unchanged

#### Scenario: Remaining stated constraints

- **WHEN** this requirement is exercised
- **THEN** An already returned stream MUST retain its own verified handle across later selection or owner drop.
- **AND** The local generation MUST NOT imply a persistent pointer or release sequence.
