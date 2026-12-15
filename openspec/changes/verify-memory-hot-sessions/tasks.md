## 1. Implementation

- [x] 1.1 Isolate closed snapshot intake from linked and ordinary sources.
- [x] 1.2 Reuse checked declaration identity for scalar dispatch and exact hot state preflight.
- [x] 1.3 Bind single-use offers to the owner and actual installed project.
- [x] 1.4 Add finite, in-memory positive and rejection controls.

## 2. Focused validation

- [ ] 2.1 Run only `cargo test --locked --offline -j 2 -p wang-core --lib interp::verified::tests:: -- --test-threads=1` on Windows and record the exact source and artifact.
- [ ] 2.2 Validate `verify-memory-hot-sessions` and `hot-reload-modules --type spec` with local OpenSpec strict.
