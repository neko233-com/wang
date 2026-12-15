## 1. Scope and implementation

- [x] Generalize the private class proof and constructor mapping without changing the runtime or public layout.
- [x] Add checked-plan, exact tuple, boundary and refusal sources and document the limited R8 extension.

## 2. Focused verification

- [ ] Run `cargo test --locked --offline -j2 -p wang-core --test generic_class_pairs --test generic_classes -- --test-threads=1` (six pair cases and four single-slot controls).
- [ ] Run `wang test tests/b04-inferred-class-pairs.test.wang --strict -j 1` and its `--native` counterpart. Compare the same fixture as main.wang under source VM, an isolated source-absent ABI 2 archive and the default Windows PE from `wang build main.wang --no-plugins -o native`. Expect lines 2, 1, 41, false, 43, 44, 45, -128, 255, wolf, 1.25.
- [ ] Copy `tests/fixtures/b04-generics/wrong-getter-slot.wang.txt` as a standalone Wang file; ordinary checking must reject construction with `E_GENERIC_CLASS_DECL` before execution.
- [ ] Check fixture formatting and validate this change plus the type-system-generics spec in strict mode.
