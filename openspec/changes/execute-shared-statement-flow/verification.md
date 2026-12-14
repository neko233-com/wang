# Local evidence

Windows x64, MSVC Rust, three Cargo jobs and offline dependencies, based on `125c6f2`. No other platform, remote CI, or release is claimed.

| Check | Observed result |
|---|---|
| `cargo check --workspace -j 3 --offline` and `cargo build -p wang-cli -j 3 --offline` | Passed |
| `cargo test -p wang-core --test executable_statement_flow --test simd_ir --test hot_transactions -j 3 --offline` | 14 passed |
| `openspec validate --all --strict` | 129 passed, no failures |
| `wang format tests/statement-flow.test.wang --check` | One checked, no changes |
| `wang test tests/statement-flow.test.wang --strict` and `--native --strict` | 4 passed each, no failures, no native unsupported files |
| `wang test tests/conformance/flow --strict -j 3` and `--native --strict -j 3` | 1,536 passed each, no failures, no native unsupported files |
| `wang run tests/statement-flow.test.wang` vs `wang build tests/statement-flow.test.wang --no-plugins -o target/f1-statement-diff` and running its EXE | Manifest `bin-aot`, exit 0 on both, identical raw stdout `statement flow: 4 scenarios\n`, both stderr empty |

In a fresh worktree, the first attempted native link reported missing `wang_list_get` in the prebuilt runtime; regenerating the local COFF runtime via `pwsh -NoProfile -File ./scripts/build-aot-runtime.ps1 -Force` and rebuilding the CLI resolved it. No generated runtime objects belong to this change. The complete integrated stable gate remains separate.
