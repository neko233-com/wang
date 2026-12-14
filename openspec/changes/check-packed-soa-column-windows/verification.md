# Verification

NEKO233, Windows x64, offline installed MSVC Rust and locally regenerated Windows native runtime.

Baseline and final raw-buffer probe: with a 5×2 table, `data.View().Sub(16,24).Set(4,255)` writes column 1 row 0 and prints 255. Both old VM/native permit that in-bounds byte operation, and the final raw API still permits it. The new `column_window(0,4,2)` rejects the same logical cross-column request in both VM and a real Windows executable, with `soa: invalid column window` and a nonzero exit.

| Command | Result |
| --- | --- |
| `cargo test --locked --offline -j 3 -p wang-core --test f2_soa_column_window --test language` | 56 passed (2 + 54) |
| `cargo build --locked --offline -j 3 -p wang-cli` | Passed |
| `wang format <new fixture / soa.wang> --check` and `wang check <new fixture>` | Passed |
| `wang layout tests/f2-soa-column-window.test.wang --type Int32ColumnWindow --json` | 8-byte logical payload, alignment 4, int32 field offsets 0/4 |
| `wang test tests/f2-soa-column-window.test.wang --strict` and `--native --strict` | 3 passed per backend, 0 failed/skipped/unsupported |
| `wang test crates/wang-core/stdlib/tests/soa.test.wang --strict` and `--native --strict` | 7 passed per backend, 0 failed/skipped/unsupported |
| `openspec validate check-packed-soa-column-windows --strict --no-interactive` | Passed |

The VM probe asserts true backing Rc identity, 60 bytes for a 5×3 int32 payload, and a 12-byte view at byte 28. Both backends observe write-through and overlap without modifying neighboring columns. Descriptor/caller use does not allocate a new packed payload; existing view metadata may allocate. No process-heap count, generic packed-array, static owner-bound Span, or reallocation invalidation claim.

The existing opt-in `--ownership` warning/error from `soa.wrap_int32` is unchanged and is the only ownership rejection observed with the new fixture.
