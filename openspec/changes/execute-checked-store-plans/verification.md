# Local evidence

Windows x64, MSVC Rust, offline Cargo with three jobs. Other platforms and remote CI are not claimed.

| Check | Observed result |
|---|---|
| `cargo check --workspace -j 3 --offline` and `cargo build -p wang-cli -j 3 --offline` | Passed |
| Core tests `executable_store_plan`, `executable_call_plan`, `executable_statement_flow`, `language` | 62 passed |
| `cargo test -p wang-cli --test cli_tools -j 3 --offline` | 43 passed, including imported globals and native retention |
| Wang suites `checked-stores`, `native_string_order`, `string_alias`, `call-arguments`, `typed-operators`, `collection_parity` | 15 passed in VM and 15 in Cranelift, no failures or native unsupported |
| `wang format … --check` on the two new Wang sources | No changes |
| Same store suite `wang run` vs fresh `wang build` (`bin-aot`), executable run | Both exit 0, exact stdout `checked stores: 3 scenarios\n`, empty stderr |
| `crates/wang-core/tests/fixtures/compound-div-zero.wang` with VM and fresh Cranelift executable | Both exit 1 and emit exactly `locate\nrhs\n`; stderr on both reports division by zero, with existing backend formatting differences |
| `openspec validate --all --strict` | 131 passed, no failures |
