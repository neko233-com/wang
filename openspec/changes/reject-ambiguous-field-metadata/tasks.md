## 1. Implementation

- [x] 1.1 Share ambiguity detection across checker, VM and field projections. Preserve the class catalog, unknown defaults and qualified lookup.
- [x] 1.2 Keep both conflicting sources, guard computed targets after operand evaluation and preserve module refusal. Add a three-module consumer and focused checks.

## 2. Windows verification

- [x] 2.1 Run `cargo test --locked --offline -j2 -p wang-core -p wang-aot --lib -- field_target_ --test-threads=1`. Check literal spans, exact keys, excluded declarations, empty projection and trim refusal. No rejected Wang inputs are run.
- [x] 2.2 Run `tests/fixtures/field-metadata.wang` from source, an isolated ABI 2 source archive without loose files and a self-linked Windows x64 executable. Compare exact output: `type:Summary\ncount\ncolumn\n+001\nUnknown\n42\n`.
- [x] 2.3 Run `openspec validate reject-ambiguous-field-metadata --strict`.

See [the focused Windows receipt](verification.md) for measured coverage and remaining limits.
