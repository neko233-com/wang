# Verification

Local Windows x64, before integration.

- 24 core regressions (`explicit_take`, `f2_borrowed_writes`,
  `f2_borrowed_returns`, `f2_borrow_retention`, `f2_move_liveness`).
- 10 CLI regressions (`readonly_borrow`, `foundation`, `f2_borrowed_returns`).
- Both ownership-aware Wang sources check clean. Strict VM and self-linked
  Cranelift runs each pass all 3 Wang tests; no skipped or unsupported cases.
- 160 OpenSpec items pass strict validation; `git diff --check` is clean.

Reachability is an approximation. Dependency bodies, arbitrary method effects,
and ownership hidden behind erased or shared handles remain outside this proof.
