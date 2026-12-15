## 1. Implementation

- [x] Extend cold global readiness to checked function slots without adding call edges.
- [x] Document how to order the binding and add VM and checker-only controls.

## 2. Verification

- [x] Run `cargo test --locked --offline -j2 -p wang-core --test global_function_readiness -- --test-threads=1`; load only the initialized query.
- [x] Validate `openspec validate require-ready-function-globals --strict` and `openspec validate language-core --type spec --strict`.
