## 1. Source

- [x] 1.1 Reject distinct eligible checked identities before defaults in the shared resolver and map literal ambiguity to the argument span.
- [x] 1.2 Replace the obsolete first-key assertion with checker and resolver controls. Add a healthy consumer with explicit module aliases and one unique reflected class.

## 2. Focused verification

- [x] 2.1 Run `cargo test --locked --offline -j2 -p wang-core --test reflected_constructor_defaults -- --test-threads=1`. Ambiguous and value-only cases are checker/resolver tests, not Wang executions.
- [x] 2.2 Stage the three files in `tests/fixtures/reflect-distinct-classes` together under `probe/src`. Compare `wang run probe`, `wang build-lib probe -o app.wanglib` then `wang run app.wanglib` without source, and the executable from `wang build probe --no-plugins -o native`. Expect 17, 25 and 0 on separate lines.
- [x] 2.3 Run `openspec validate reject-ambiguous-reflected-constructors --strict`.
