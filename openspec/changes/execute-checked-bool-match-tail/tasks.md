## Implementation

- [x] Derive the Bool terminal proof exclusively in the checked exact-scalar projection.
- [x] Add structural falsifiers, executable register result/trace/trap proof, and scoped read-window coverage.

## Validation

- [x] Run the exact affected Rust selectors in the grouped isolated Windows build.
- [x] Run `openspec validate execute-checked-bool-match-tail --strict` and record staged evidence before acceptance.
