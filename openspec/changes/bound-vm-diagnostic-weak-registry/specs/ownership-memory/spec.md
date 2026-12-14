## ADDED Requirements

### Requirement: Passive VM heap diagnostics prune their own dead weak entries

The VM MUST discard stale weak heap-diagnostic references in adaptive batches even when analysis snapshots are never requested. A snapshot MUST count only live tracked slots. Registry maintenance MUST NOT free a live value, collect reference cycles, report allocation bytes, or change Wang semantics.

#### Scenario: Many short-lived values without an observer

- **WHEN** a program creates and drops many tracked values while a small set stays live and no snapshot runs
- **THEN** dead registry entries are pruned in batches rather than accumulating with allocation history, and a subsequent snapshot reports only the live set
