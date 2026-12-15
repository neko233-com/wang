## 1. Source

- [x] Track checked local class candidates through lexical initialization, assignments and reachable exits.
- [x] Feed closed and open candidate sets to the existing cold-read check without changing runtime dispatch.
- [x] Add finite healthy and checker-only controls and document the compatibility change.

## 2. Verification

- [x] Run `cargo test --locked --offline -j2 -p wang-core --test cold_local_interface_flow --test global_interface_initialization --test global_interface_parameters --test global_interface_store --message-format=json-render-diagnostics -- --test-threads=1`. Only the valid initialized program executes.
- [x] Run strict OpenSpec validation for `check-cold-local-interface-flow` and `language-core`.
