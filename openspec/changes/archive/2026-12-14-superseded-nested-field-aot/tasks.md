## 1. Native field binding

- [x] 1.1 Accept temporary handles and add regression case.
- [x] 1.2 Compare interpreter, MSVC and strict Clang results, run compiler checks.

- [x] 1.3 Avoid starting workers from join on a single-threaded target, check exit status and rerun coroutine parity.

## Verification (2026-12-12, Windows x64)

- cargo check --workspace, cargo test (194), debug and release CLI builds passed with stable-x86_64-pc-windows-msvc. Default GNU Rustup attempted a toolchain recovery and failed on a cargo.exe conflict; no global default was changed.
- pwsh -NoProfile -File scripts/verify-aot.ps1 passed all eight on MSVC. Standalone Emscripten 4.0.23 C++17 (-fexceptions -sENVIRONMENT=node -sEXIT_RUNTIME=1, --no-plugins) returned 0 under Node; stdout SHA256 4AEDE6179B448EA5B1836E2CAAFF44586CAA4DDEA3D96CB9319C6DA82DA4EF74 identical to interpreter. Local outputs build/game-clang and build/game-pool-parity.log.
- Wang interpreter suite 158 passed / 1 skipped, tests/ native 39 passed. External library tasks test-libraries and aot-libraries both stopped: libraries/wang-redis is absent. Not a release sign-off.
