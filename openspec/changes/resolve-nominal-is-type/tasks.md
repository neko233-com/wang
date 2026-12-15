## 1. Source

- [x] 1.1 Share checked class/interface name resolution between the literal checker and VM. Match actual class and declared interface keys only.
- [x] 1.2 Add checker-only and resolver-only collision controls and a healthy VM fixture with two modules defining identical Order shapes and distinct roles.

## 2. Focused verification

- [x] 2.1 Run `cargo test --locked --offline -j2 -p wang-core --lib -- reflection::type_probe::tests::nominal_probe_ --test-threads=1`. Never execute the ambiguous queries.
- [x] 2.2 Stage `tests/fixtures/reflect-nominal-probe` as a three-source project. Compare `wang run probe` with `wang build-lib probe -o app.wanglib` and then `wang run app.wanglib` in isolation without loose sources. Expect 42 plus LF.
- [x] 2.3 Run `openspec validate resolve-nominal-is-type --strict`.
