## 1. Implementation

- [x] Extend only the shared required-initializer predicate and document the source migration.
- [x] Add check-only rejection and compatibility controls, plus a finite VM value test and Wang order witness.

## 2. Focused verification

- [ ] Run `cargo test --locked --offline -j2 -p wang-core --test initialized_any_globals --test f2_global_init_order -- --test-threads=1` (5 + 12). Never load the rejected inputs.
- [ ] Run `wang test tests/initialized-any-globals.test.wang --strict -j 1` and `wang format tests/initialized-any-globals.test.wang --check`.
- [ ] Copy the healthy fixture as `main.wang`. Compare `wang run main.wang` with an isolated source-absent `wang run program.wanglib` from `wang build-lib main.wang -o program.wanglib`. Check only the supported integer trace on the standalone Windows x64 image from `wang build main.wang --no-plugins -o native`. Require `1234\n`, not a native proof of the dynamic payload.
- [ ] Validate `openspec validate require-initialized-any-globals --strict` and `openspec validate language-core --type spec --strict`.
