## 1. Implementation

- [x] 1.1 Specify file ownership and expose the optional positive Win64 native budget.
- [x] 1.2 Admit atomically, drain both streams and verify owned cleanup on every exit.
- [x] 1.3 Keep file errors separate from test results and retain the original diagnostic.
- [x] 1.4 Add bounded CLI, finite descendant and concurrent file fixtures.

## 2. Windows verification (pending coordinated build)

- [ ] 2.1 Run `openspec validate own-win64-native-test-processes --strict`.
- [ ] 2.2 Run `cargo test --locked --offline -j2 -p wang-cli --bin wang native_test::`.
- [ ] 2.3 Run `cargo test --locked --offline -j2 -p wang-cli --test native_first_failure --test native_process_owner -- --test-threads=1` inside an independent bounded Windows Job. Verify the guard never fires and final active count is zero.
- [ ] 2.4 Record the tested revision, exact CLI digest and observed ownership/exit evidence before acceptance.
