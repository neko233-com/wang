## Implementation

- [x] Put checked console output behind the preserving VM transaction and reject provisional input before host dispatch.
- [x] Add focused Rust witnesses for rejection, commit order/retirement, and bounded staging.

## Validation

- [x] Compile the isolated Windows hot_console_publication harness with Cargo and run its three exact tests. Preserve the initial fixture-only failure and rerun only that corrected case.
- [x] Validate this change with `openspec validate stage-hot-console-publication --strict` and record actual evidence before acceptance.
