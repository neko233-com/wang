## 1. Implementation

- [x] Share the cold call effect classifier and preserve existing direct/interface/local callback behavior.
- [x] Track immutable source-owned global callback and alias identities and enforce root-relative readiness before following those edges.
- [x] Add healthy VM and checker-only controls, with the user and specification notes.

## 2. Verification

- [ ] Run `cargo test --locked --offline -j2 -p wang-core --test cold_source_callbacks -- --test-threads=1` and the affected global readiness and query alias controls. Only the initialized Count/Map fixture executes.
- [ ] Validate the `check-cold-source-callbacks` change and canonical `language-core` spec in strict mode.
