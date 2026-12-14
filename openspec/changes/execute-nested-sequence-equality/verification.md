# Windows x64 verification

NEKO233, direct MSVC Rust toolchain, offline Cargo with 3 jobs. No changes to the C runtime or tracked build artifacts.

- Reproduced with the exact same scratch program and default `wang build --no-plugins` (`wang.pack.json` target `bin-aot`): the VM printed six `true` lines; the old PE printed five `false` lines then `true`. The new PE prints all six `true` lines. Both executions exit successfully. Covered independently allocated arrays, lists, mixed arrays/lists, float32 signed zero, shared vs distinct inner NaN.
- `cargo test --locked --offline -j 3 -p wang-core --test scalar_sequence_equality -p wang-cli --test scalar_sequence_equality`: 2 core tests and 4 Windows CLI tests. The actual PE tests compare stdout/stderr and exit with the VM, cover operand effects/mutation, mixed 3-level sequences, and inferred arrays of 32/33/34 levels (alias, empty and cutoff cases). The same concrete `[List<Cell>]` comparison still works in the VM but fails native build with the intended leaf diagnostic and no pack.
- `cargo check --workspace --locked --offline -j 3` and `cargo test --locked --offline -j 3 -p wang-core -p wang-aot -p wang-cli` passed (one existing ignored case).
- Source-built CLI: `wang format tests --check` checked 166 files. Whole `wang test . --strict -j 3` passed 56,302, skipped 4 expected cases, failed 0. Whole `wang test . --native --strict -j 3 -q` passed the same 56,302 across 211 executable groups, failed 0, unsupported 0. Expected skips: `examples/tests.test.wang::test_skipped`, the two hosted POSIX tests, and the hosted native UTF-8 log-path case.
- `openspec validate --all --strict`: 179 passed, 0 failed. Existing archive advisory notices for older changes are not new failures.
- Linux, macOS, cross-compilation, and general equality for erased, readonly, class/map leaves were not verified by this Windows change.
