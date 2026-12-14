# Verification

NEKO233, Windows x64, offline MSVC Rust and regenerated local Cranelift runtime.

Baseline on both VM/native: `1.5 as uint32` prints 1; casting 1069547520 to float32 is numeric and prints 1069547520.0. Writing the first value through an int32 table stores `01000000`, not binary32 bits `0000c03f`. Ordinary checking did not have `soa.float32_column`.

| Command | Result |
| --- | --- |
| `cargo test --locked --offline -j 3 -p wang-core --test f2_fixed_float32_column --test f2_soa_column_window --test language` | 59 passed (3 + 2 + 54) |
| `cargo build --locked --offline -j 3 -p wang-cli` | Passed |
| `wang format tests/f2-fixed-float32-column.test.wang --check`, `wang format crates/wang-core/stdlib/soa.wang --check`, ordinary fixture check | Passed |
| `wang test tests/f2-fixed-float32-column.test.wang --strict` | 3 passed, 0 skipped/failed |
| `wang test tests/f2-fixed-float32-column.test.wang --native --strict` | 3 passed, 0 failed/unsupported |
| `openspec validate add-fixed-float32-column --strict --no-interactive` | Passed |

The VM test observes one actual Bytes byte vector of length 4,000,000. Both backends assert the same logical byte length and write/read the first or last slot without affecting adjacent bytes. The raw codec pins little-endian 1.5, signed zero, minimum subnormal, infinity and distinct quiet/signaling NaN payloads, plus 128 deterministic arbitrary words. Both VM and direct Windows native reject an index equal to the row count. No numeric NaN conversion occurs in this stage.

This is the payload size, not total allocated heap size. Runtime Bytes metadata, allocator overhead and the native trailing byte are separate; the column's class descriptor is separate too. No native process allocation instrumentation, generic packed-array ABI, or F2 closure.
