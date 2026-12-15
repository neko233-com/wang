## 1. Implementation

- [x] 1.1 Make reads for existing snapshot storage fallible without changing migration order or identity.
- [x] 1.2 Protect class names in mismatch diagnostics and document Rust host usage.
- [x] 1.3 Add stand-alone helper checks and shared-reader VM controls.

## 2. Local verification

- [x] 2.1 Run `cargo test --locked --offline -j 2 -p wang-core --lib interp::hot_snapshot::tests:: -- --test-threads=1` on Windows.
- [x] 2.2 Run `openspec validate guard-hot-snapshot-reads --strict` and `openspec validate hot-reload-modules --type spec --strict`.
