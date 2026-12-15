# Focused Windows validation: deterministic bounded draws

This is a plan, not measured evidence. Use one default Windows build on
the actual integrated source. Run the narrow Rust filter before the CLI
consumer. The static refusals use `build_sources` only; never execute
rejected examples. Do not repurpose an earlier compiler image.

```powershell
cargo test --locked --offline -j 2 -p wang-core --test effect_contracts -- deterministic_int_record_ --test-threads=1
cargo build --locked --offline -j 2 -p wang-cli
```

Require four selected Rust tests. Cover resolved names across modules,
transitive output, a discarded field reading a clock, signed conversion
operands, other widths and effects, class versus value, nested and non-int32
records, parameter rejection and the existing read-only field diagnostic.
Check the exact embedded [MINSTD module](../../../crates/wang-core/stdlib/minstd.wang)
and record the shared executable and aggregate dependency hashes.

## Independent reference

Use arbitrary-precision integers. For input `s, b, k` from the table let
`m = 2147483647` and `cap = floor((m − 1) / b) × b`. For each `j = 1..k`
compute `r = s × 48271^j mod m` from the **original** checkpoint. If
`r <= cap`, return `(r, (r − 1) mod b, j)` at the first such step.
Otherwise return `(s, −2, 0)` at budget exhaustion. No Wang RNG, floating
point arithmetic or system clock is needed.

| Seed | Exclusive bound | Budget | Expected state, index, consumed |
| ---: | ---: | ---: | --- |
| 2147483646 | 1073741824 | 2 | 2147483646, −2, 0 |
| prior result state | 1073741824 | 3 | 856088761, 856088760, 3 |
| 2147483646 | 1073741824 | 3 | 856088761, 856088760, 3 |
| first successful state | 1073741824 | 1 | 232763010, 232763009, 1 |
| 1 | 1 | 1 | 48271, 0, 1 |
| 1 | 2147483646 | 64 | 48271, 48270, 1 |
| 233 | 12 | 1 | 11247143, 10, 1 |

The [consumer](../../../tests/fixtures/deterministic-integer-draw.wang)
prints each triple as three signed decimal lines. Compare every byte:
21 LF-terminated lines, no BOM, 120 bytes, SHA-256
`6C94C72C8500D04618C08F78FD9F0B1FE96888B36333934FF9D87FB8F2DEA21D`.

## Grouped execution

Run under individually bounded, pre-enrolled Windows Jobs. Save both
streams through EOF, the exit status, and the final active member count.
Record the actual source, bundle, executable and native report hashes.

```powershell
wang test crates/wang-core/stdlib/tests/minstd.test.wang --strict -j 1
wang test crates/wang-core/stdlib/tests/minstd.test.wang --strict --native -j 1
wang run examples/replay_spawns.wang
openspec validate prove-deterministic-integer-records --strict
openspec validate effect-contracts --type spec --strict
openspec validate stdlib-minstd --type spec --strict
```

- Require 10 cases in each file-specific mode, none skipped or unsupported.
  The existing example must still print 641, 1003 and 221 (three LF lines).
  Check exact copies of the module and new fixture alone in an empty
  directory with `wang format . --check`.
- Stage the fixture as `main.wang`. Use `wang run main.wang`,
  `wang build-lib main.wang -o app.wanglib` and
  `wang build main.wang --no-plugins -o native`. Require the two exact
  ABI2 sources, the one import link and a default AMD64 PE32+ image.
  Move the staged source aside. Run `wang run app.wanglib` in isolation
  with only the archive and a fresh home; execute the native image
  directly. Check the same reference in source VM, cold VM and native.
- No broader replay, benchmark, platform or schedule claims.
