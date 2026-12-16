## Implementation

- [x] Validate the requested root profile at filesystem loader admission.
- [x] Add focused permission witnesses for early rejection, dependency inheritance/omitted defaults, and a removed watch profile.

## Validation

- [ ] Run `cargo test --locked --offline -j2 -p wang-core --test selected_module_profile` on the integrated Windows stage.
- [ ] Run `openspec validate reject-unresolved-root-module-profiles --strict` and record actual evidence before acceptance.
