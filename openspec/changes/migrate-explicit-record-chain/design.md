## Context

PR3 can accept an older compatible record. PR5 instead needs exact source and seed releases and newly required fields. Calling PR3 at a compatible hop cannot produce the exact bytes required by the next PR5 step. In addition, neither endpoint of an untyped-tombstone → pinned-tombstone pair records the original active type.

## Decisions

- The Rust caller supplies a checked starting project, schema ID, immutable input and 1–32 ordered steps. `Reencode` allows only compatible adjacent transitions; `Fill` supplies a complete exact seed for a transition adding required IDs. All transitions enforce release evolution, checked version addition and exact payloads. The one-step fill remains separately available; there is no automatic migration on import.
- Each hop uses the existing WNGR1 reader and canonical writer. Check every payload before dropping old IDs or ignoring retained seed values. Require an existing pin or a witnessed active wire before accepting a new pin. An old untyped tombstone is still usable without adding a pin. This extra history proof belongs only to the route, not to pairwise release checking.
- Only the prior result and the next result are needed, not a vector of encoded releases. Each hop consumes at most two records and emits one, each ≤1 MiB and ≤1024 active fields. At most 32 × 1024 active wire identities can be remembered across a route; cost of inspecting checked declarations, including their reserved IDs, is additional. The limit is per call and does not imply a heap or elapsed-time guarantee.
- Errors identify the first failing step (one-based). The caller receives no intermediate vector. No globals, filesystem, code execution, handle registrations or rollback callback participate.

## Scope and risks

Preserve PR1–PR5 and all existing C entry points. A route checks supplied metadata; it cannot certify the caller's release history or detect a valid but tampered scalar. No support for object graphs, arbitrary type conversions, unbounded histories, signing or file replacement. Windows Rust validation only; a Rust test is not evidence of a new consumer or a DLL change.

## Verification

Use a private bounded Job per command on Foshan. The existing `f4_portable_records` group includes old width, schema, tombstone and hot-state controls. Check independent little-endian outputs and the refusal matrix; do not run a second Cargo group.

```pwsh
cargo test --locked --offline -j 2 -p wang-core --test f4_portable_records -- --nocapture --test-threads=1
openspec validate migrate-explicit-record-chain --strict
openspec validate portable-records --type spec --strict
```
