## 1. Implementation

- [x] 1.1 Keep virtual import collision evidence on the checked targets without changing successful resolution or wire data.
- [x] 1.2 Share a per-swap checked owner map across globals, nominal types and marked schema preflight. Reject uncertain affected state before initialization.
- [x] 1.3 Add focused cold image and virtual-link cases and document the fallback.

## 2. Verification

- [ ] 2.1 Run `cargo test --locked --offline -j 2 -p wang-core --test hot_archive_bindings` on the pinned Windows candidate. Check reversed aliases, local reservations, edited bytes and retry, duplicate owners, ambiguous alias and indirect importer.
- [ ] 2.2 Validate `openspec validate preserve-linked-hot-slots --strict` and `openspec validate hot-reload-modules --type spec --strict` offline.
