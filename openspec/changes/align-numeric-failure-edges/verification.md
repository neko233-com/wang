# Local evidence

Windows x64 on MSVC Rust with offline Cargo. The preceding revision `9bdc05d` printed `lhs\nrhs\n` and failed with `cannot compare NaN` in the VM. Native printed `lhs\nrhs\nunreachable\n` and exited 0 for the same runtime-generated NaN program.

| Check | Observed result |
|---|---|
| Offline Cargo workspace check and source CLI build, three jobs | Passed |
| Core `numeric_failure_edges`, `executable_store_plan`, `simd_ir`, `effect_contracts` | Total 17 passed |
| `cargo test -p wang-cli --test test_groups -j 3 --offline` | 6 passed, including native zero-divisor case isolation |
| Wang strict VM and native `numeric-edges`, `typed-operators`, `checked-stores` | 8 passed each, no unsupported |
| Fresh `bin-aot` positive fixture vs `wang run` | Exit 0, stdout raw bytes `numeric edges: 2 scenarios\n`, empty stderr on both |
| `ordered-nan.wang`, with each of four relations and NaN on either side | Eight fresh `bin-aot` executables each matched the VM: exit 1, stdout raw bytes `lhs\nrhs\n`, diagnostic includes `cannot compare NaN` |
| `openspec validate --all --strict` | 132 passed, 0 failed |

Reproduce with `wang run crates/wang-core/tests/fixtures/ordered-nan.wang` and `wang build crates/wang-core/tests/fixtures/ordered-nan.wang --no-plugins -o target/nan-check`, then run the resulting executable. Swap the NaN-producing operand and repeat with the remaining ordered operators. Diagnostic rendering differs across backends; message, nonzero status and observable stdout agree. Other platforms, CI, and complete exception cleanup are not claimed.
