## 1. Local lifetime checking

- [x] Identify the direct identifier gap at Bind and the separate Win64 alias limitation.
- [x] Extend the checked lexical origin, update the ownership guide, and add focused checker and VM fixture cases.

## 2. Focused Windows checks

- [ ] Run `cargo test --locked --offline -j 2 -p wang-core --test checked_arena_lifetimes`. Only assert diagnostics for rejected sources.
- [ ] Copy `crates/wang-core/tests/support/checked_arena_aliases.wang.txt` as `main.wang` in fresh scratch. Verify `wang run main.wang` and a cold run of the sole `wang build-lib` archive print `checked local arena aliases passed`.
- [ ] Record the explicit native limitation for the healthy alias program and check the original `tests/checked-arena-lifetimes.test.wang` direct-frame control in a real default Windows PE.
- [ ] Check changed Rust formatting, whitespace and strict OpenSpec validation.
