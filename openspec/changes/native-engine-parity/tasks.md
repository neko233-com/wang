## 1. Implementation and verification

- [x] 1.1 Root: crates/wang-aot/src/lib.rs and pointer lowering module, ffi tests and docs/ffi.md
- [x] 1.2 Runtime: crates/wang-aot/src/runtime.c pointer lifetime, diagnostics and strings
- [x] 1.3 Log: crates/wang-aot/src/logging.rs and log_runtime.c, log tests and docs/logging.md
- [x] 1.4 FS: crates/wang-aot/src/runtime_types.c, FS tests and docs/fs.md; root integrates dispatch in lib.rs
- [x] 1.5 Root: runtime objects, CLI builds, language checks, BlackEngine regression and visual readback. Keep gaps explicit.
- [x] 1.6 Root: large PE layout, regression for relocation data >16 KiB, actual native URP output
- [x] 1.7 Root: repeated test discovery with parent links, interpreter ancestor guard and wang2cpp logging parity.

## Verification — Windows x64, 2026-12-12

- Rebuilt the four runtime objects with pwsh -NoProfile -File scripts/build-aot-runtime.ps1 -Force before building the CLI. Cargo check --workspace and cargo test passed (194 Rust tests). Compiler warnings remain.
- scripts/verify-native-ffi.ps1: integer and pointer output parity, sqrt and mixed ldexp native values, eight negative fixtures. tests/native-{pointer,fs,log}.test.wang: nine tests passed on both backends. Both stdout and stderr matched in the fixed-clock logging probe.
- BlackEngine build/be-native-final.log: 769 interpreter, 769 native, 106 native files, no unsupported. scripts/verify-native-frame.ps1: RTX 5070 Ti, 160×96, 4085 scene pixels, 522 colors, equal stdout/stderr and PNG SHA-256 58D7F6F15AB1EC14AC5191A6A68FD9EFF7E359B4D646D1EA3B4CAC9DDD5D4029. Offscreen only.
- Wang test examples: 20 passed, one skipped. Wang test .: 157 passed, one skipped. tests/ native: 38 passed, zero unsupported. Seven wang2cpp samples matched the interpreter (coroutine per-worker order, logging without timestamps including console routes and file).
- These are not release gates passed across every target. The separate Wang full native suite ran 97 tests without failures but reported 10 unsupported files (byte arrays, mutable globals, FsSeek, ordered JSON, arena/arc and sync). test-libraries and aot-libraries stopped because the external wang-redis checkout is absent. Apple, Android and other ABIs were not verified by this compiler change.
