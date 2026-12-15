## 1. Bounded checker and regression sources

- [x] Restrict the cold read scan to possible ordered boolean arms in direct initializers and checked synchronous helpers.
- [x] Add a shared Wang program and Rust checks for guards, nested results, exact diagnostics and static coverage.

## 2. Focused verification

- [ ] Run `cargo test --locked --offline -j2 -p wang-core --test f2_global_init_order boolean_match_initialization_ -- --test-threads=1` (4 tests).
- [ ] Compare `wang run tests/f2-global-init-match.test.wang`, the source-absent VM package and the actual Windows PE built with `wang build-bin tests/f2-global-init-match.test.wang --backend native --no-plugins`. Expect lines 7, 11, 22, 31, 1 and exit 0; the last line counts guard evaluations.
- [ ] Validate only `openspec validate refine-boolean-match-initialization --strict`.
