## 1. Implementation

- [x] 1.1 Use a common class identity check for the four declaration selectors, retaining explicit namespace lookup and unknown defaults.
- [x] 1.2 Preserve both class dependencies in native projection, reuse the argument-order guard, and add pure checks and a three-module consumer.

## 2. Focused Windows verification

- [x] 2.1 Run `cargo test --locked --offline -j2 -p wang-core -p wang-aot --lib -- class_metadata_ --test-threads=1`. Check literal spans, exact keys, namespace separation, empty projections and pruning without running any rejected program.
- [x] 2.2 Compare `tests/fixtures/class-metadata.wang` from source, a new ABI 2 archive without loose sources, and a self-linked Windows x64 executable. Require exactly `type:Report\nentity\n+001\nunits\n42\n` on each stdout.
- [x] 2.3 Run `openspec validate reject-ambiguous-class-metadata --strict`.

See [the focused Windows receipt](verification.md) for measured coverage and remaining limits.
