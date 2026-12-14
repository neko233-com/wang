## 1. F2 local-move analysis

- [x] Preserve lexical binding identity and join only reachable fallthrough, break and continue edges.
- [x] Iterate loop heads to a fixed point and check return reads.
- [x] Add source-span rejection regressions and a shared positive Wang fixture.
- [x] Record Windows Rust, opt-in CLI, VM/native and OpenSpec verification.

## 2. Boundaries

- [x] Document what remains outside this opt-in check; do not mark F2 complete.
- [x] Confirm the change introduces no syntax, grammar, AST or protocol changes for the three editor integrations.
