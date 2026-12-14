## Validation

- [x] Exact NEKO233 Windows x64 baseline bc1e09e reproduced plaintext check/setup output, mixed JSON/text initialization, and plaintext runtime failure despite the flag.
- [x] cargo test --locked --offline -p wang-cli --test run_diagnostics --test f5_query_diagnostics: 7 passed. Verify discovery, profile, type error, initializing division by zero, nested runtime notes, unchanged stdout and an explicit exit code 7. Existing check JSONL, query JSON, UTF-8 location and text diagnostics remain verified.
- [x] Scoped Rust formatting, git diff --check, and strict OpenSpec for fix-source-run-jsonl and tooling-lsp.
- [x] No native, archive/watch, checker, runtime or target ABI changes. No full/cross-platform gate claimed.
