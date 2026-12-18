## 1. Source

- [x] Add one optional Wang package and one partial catalog row; keep raw dependencies unchanged.
- [x] Add three small cases, one shared main, a raw/typed policy pair and documentation.

## 2. Focused Windows verification

- [x] Check registry/catalog consistency and both profile outcomes, including Math denial under a package alias.
- [x] Check the scoped Wang suite, exact VM, source-absent ABI2 and self-linked Win64 outputs, and read-only formatting.
- [x] Validate only this change and the soa spec; record actual artifact and output hashes before claiming backend support.

See [actual Windows evidence and the original wrapper status](verification.md). The commands below are a standalone reproduction, not a second run.

### Reproduction

Use the same candidate throughout. Run `cargo test --locked --offline -j2 -p wang-core --lib builtin_packages::tests::` for the two registry checks. Use `wang test crates/wang-core/stdlib/tests/soa_float.test.wang --strict -j 1` and `wang format <file> --check` on the changed Wang sources.

In a fresh directory copy the suite as `main.wang`. Run `wang run main.wang`, `wang build-lib main.wang -o numeric.wanglib` and `wang build main.wang --no-plugins -o native`. Transfer just the archive to a source-free directory and run `wang run numeric.wanglib`; run the emitted PE separately. All three must exit successfully and emit exactly `soa float32 passed` followed by LF.

In another empty directory copy the two source files from `tests/fixtures/soa-float-policy` and rename a copy of `wang.toml.in` to `wang.toml`. Run `wang check Raw.wang --profile raw --json` and `wang check Typed.wang --json` (success), then `wang check Typed.wang --profile raw --json` (failure with `E_MODULE_DENIED` for Math in `soa_float.wang`, not a missing import). Do not run the denied source.

Use `openspec validate add-numeric-soa-column --strict` and `openspec validate soa --type spec --strict` only.
