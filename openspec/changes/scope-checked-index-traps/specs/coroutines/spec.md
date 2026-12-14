## ADDED Requirements

### Requirement: R16-fallible-index-traps — Checked reads in a scoped worker

A running checked `Task.LaunchFallible` worker MUST recover out-of-bounds typed index reads through its scoped failure path after evaluating the receiver, then the index, once each. The extent MUST belong to the actual storage or view window. Ordinary calls MUST retain their ordinary getter and failure behavior.

#### Scenario: Negative index, exact extent, and empty storage
- **WHEN** a typed array, list, bytes or view read falls outside its extent
- **THEN** the active fallible task emits one bounds diagnostic, skips the continuation and finishes as failed after supported cleanup.

#### Scenario: View with nonzero base offset
- **WHEN** the first byte of a checked nonzero-offset view is read in a fallible worker
- **THEN** the read succeeds at view index zero and index equal to the view length fails even if the parent buffer is larger.
