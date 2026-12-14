# Focused Windows verification

Baseline `44ce80352a97e0bf67695c69dc392b7044437d9a`, producer SHA-256 `94490AB427386F0C1652A5DDA0E8B786F6C3EDFD76C47583F9ABB6A80E2BF85D`. The source checker and VM preflight previously disagreed about permission for a free builtin. No validation depends on running disallowed code.

- `openspec validate align-checked-builtin-admission --strict`
- `cargo test --locked --offline -j 2 -p wang-core --test wanglib_gate --test test_runtime_gate --test stdlib_policy`

The new cases check the callee span and distinguish an unknown function from a permission failure. Only allowed programs run: the authorized builtin prints `42`; user functions named `Math` and `ToString` print `local`. Restricted baked and host-profile checks inspect admission failures without executing the candidate. The existing additional-declaration test holds the program's real `Io` permission constant.

Result: OpenSpec strict passed; `wanglib_gate` 9/9, `test_runtime_gate` 2/2 and `stdlib_policy` 20/20 passed. No ignored tests. The job drained to zero within its deadline; the existing CLI digest was unchanged. No full suite, native or cross-platform acceptance is implied.

## Integrated Windows receipt

Exact combined code 929dcff506e451c0b1753824923c4edfc63c6bcd, CLI SHA-256 5A74A1DF376B6D9762BA4FB8B0DFD373E6DC7D5147F7556AC372A3C1FDF05320. All 31 directed checks passed. Denied conditions were tested only as checker or archive admission failure, without executing denied calls. The explicitly permitted positive project passed check, source run, library build and isolated cold run; both runtimes printed exactly 42 and the ABI2 policy retained the declared allow-list.
