# Local evidence

Windows x64 with MSVC Rust, based on the executable statement IR slice. Other platforms, remote CI and releases are not claimed.

On the preceding revision, a detached worker called with a Channel, bool, float64 and uint64 max printed `11` instead of `22` under the VM; native compilation rejected a f64 argument in an i64 task-context slot. Both now produce `22` as asserted by the committed regression.

| Check | Observed result |
|---|---|
| Offline workspace Cargo check and CLI build, three jobs | Passed |
| Cargo core executable-call, executable-statement, language, effect-contract and SIMD tests | 70 passed |
| `cargo test -p wang-cli --test cli_tools -j 3 --offline` | 43 passed, including native retention, pruning and extension dispatch |
| `wang format tests/checked-calls.test.wang --check` | One checked, no changes |
| `wang test tests/checked-calls.test.wang --strict` and `--native --strict` | 2 passed each, no native unsupported |
| `wang test tests/conformance/structures --strict -j 3` and `--native --strict -j 3` | 5,120 passed each, no failures/unsupported |
| `wang test examples/tests.test.wang --native --strict -j 3` | 29 passed, no failures/unsupported |
| `wang run` vs default Cranelift `wang build --no-plugins`, same fixture | Manifest `bin-aot`, both exit 0, identical raw stdout `checked calls: 2 scenarios\n`, stderr empty |
| `openspec validate --all --strict` | 130 passed, no failures |
