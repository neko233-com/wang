## 1. Proof

- [x] Admit checked floating division, remainder and local compounds in NoPanic only.
- [x] Continue proving operands and callees; keep existing integer, ordered comparison, erased type and cast refusals.

## 2. NEKO233 Windows x64

- [x] Exact `8f11910` rejected the annotated normalization and phase-wrap helpers in both check and build. The unannotated twin completed with +∞, NaN, signed zero and -∞ in source VM and an actual default Win64 PE.
- [x] `cargo test --locked --offline -p wang-core --test effect_contracts`: 14/14, including transitive float-divisor I/O rejection and unchanged integer/ordered-comparison/erased/cast refusals.
- [x] `cargo test --locked --offline -p wang-cli --test nopanic_float_divrem`: 1/1; annotated source VM, actual built/loaded `.wanglib` and newly built/executed self-linked Win64 PE all printed `2139095040 / 2143289344 / 9221120237041090560 / 9223372036854775808 / 4286578688 / 9221120237041090560`. Verified binary32/binary64 div/rem and local compounds, with no new rounding behavior.
- [x] `wang test tests/checked-nopanic-float-divrem.test.wang --strict` and `--native --strict`: 1/1 each, 0 unsupported; Wang format, strict change and active effect OpenSpec, staged diff checks passed.

No VM, PE backend, runtime or tracked asset changes. No full stable or non-Windows gate.
