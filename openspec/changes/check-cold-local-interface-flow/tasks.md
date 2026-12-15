## 1. Source

- [x] Track checked local class candidates through lexical initialization, assignments and reachable exits.
- [x] Feed closed and open candidate sets to the existing cold-read check without changing runtime dispatch.
- [x] Add finite healthy and checker-only controls and document the compatibility change.

## 2. Verification

- [ ] Run `cargo test --locked --offline -j2 -p wang-core --test cold_local_interface_flow -- --test-threads=1`. Only the valid initialized program executes.
- [ ] Run strict OpenSpec validation for `check-cold-local-interface-flow` and `language-core`.
