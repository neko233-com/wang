## 1. Implementation

- [x] 1.1 Reuse statement publication on the checked empty while backedge after the cancellation check.
- [x] 1.2 Document the exact restartable scope in `docs/hot-reload.md`.
- [x] 1.3 Add finite in-memory publication, rejection, ownership and exclusion controls.

## 2. Windows focused checks

- [ ] 2.1 Run `cargo test --locked --offline -j 2 -p wang-core --test hot_condition_boundary -- --test-threads=1`.
- [ ] 2.2 Run `openspec validate publish-between-empty-while-conditions --strict` and `openspec validate hot-reload-modules --type spec --strict`.
