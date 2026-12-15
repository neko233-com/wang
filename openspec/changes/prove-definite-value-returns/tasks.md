## 1. Implementation

- [x] Keep structural and generic certificates intact; add the ordinary-function edge proof and document the limits.
- [x] Add a finite Wang fixture for local class values, optional zero versus absence, inner loop exit and a skipped side effect. Keep incomplete/divergent examples in check-only tests.

## 2. Focused verification

- [ ] Run `cargo test --locked --offline -j2 -p wang-core --test definite_value_returns --test f2_definite_initialization --test f2_void_value_slots -- --test-threads=1` (5 + 5 + 7).
- [ ] Run `wang test tests/definite-value-returns.test.wang --strict -j 1` and `wang format tests/definite-value-returns.test.wang --check`.
- [ ] Copy only the healthy fixture as `main.wang`. Compare `wang run main.wang`, a clean source-absent `wang run program.wanglib` from `wang build-lib main.wang -o program.wanglib`, and the standalone Windows x64 PE from `wang build main.wang --no-plugins -o native`. Require exactly `7\n9\n0\n-1\n4\n3\n0\n`.
- [ ] Validate `openspec validate prove-definite-value-returns --strict` and `openspec validate type-system-generics --type spec --strict`.
