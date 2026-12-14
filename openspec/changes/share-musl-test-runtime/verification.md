## Native Kiri verification

- Private, network-disconnected Kiri container, Linux x86_64, Rust 1.100.1
  on the repository's pinned Alpine Rust digest and native
  `x86_64-alpine-linux-musl` GCC.
- Actual `strace -f -e trace=execve` over six files with `--native --strict -j 4`:
  ordinary per-file path (explicit absolute CC, same GCC) **12 cc1 codegens**;
  one shared session **2 codegens and 2 preprocessing launches**. A second
  CLI process repeated 2+2, ruling out persistent reuse. All three reports
  are byte-identical: 6 passed, 0 failed, 0 unsupported.
- `cargo test --locked --offline --target x86_64-unknown-linux-musl -p wang-aot
  --lib musl_test_runtime::tests::shared_musl_stage_matches_the_cold_static_executable_across_workers
  -- --exact`: two concurrent workers within one test runtime use two
  verified objects, produce byte-identical static ELFs to the legacy path,
  execute with identical output, and remove the process-owned temporary
  stage on drop. The test rejects a dynamic interpreter.
- No change to current gate scripts, per-file Wang code generation, or
  ordinary hosted compile/link semantics.
