## 1. Source

- [x] 1.1 Share literal nominal projection with the checked VM resolver and guard native emission with existing SSA origins and module policy.
- [x] 1.2 Add separate compiler-only refusals, a normal three-module consumer and usage limits.

## 2. Focused Windows verification

- [x] 2.1 Run `cargo test --locked --offline -j 2 -p wang-aot --lib -- reflection::nominal::tests::native_nominal_ --test-threads=1`. No rejected source is linked or run.
- [x] 2.2 Stage `tests/fixtures/native-nominal-probe.wang` as `probe/src/main.wang` with `reflect-nominal-probe/{bids,asks}.wang`. Compare `wang run probe`, a new `wang build-lib probe -o app.wanglib` run without loose sources in a fresh home, and the actual self-linked executable from `wang build probe --no-plugins -o native`. Require exactly `7\n42\n` on stdout for each.
- [x] 2.3 Check `openspec validate guard-native-nominal-probes --strict` separately from runtime evidence.

See [the measured Windows receipt](verification.md) for the exact scope and limits.
