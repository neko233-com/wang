## 1. Wang C++17
- [x] 1.1 Borrow synchronous call arguments; keep escaping values owned.
- [x] 1.2 Runtime and generated code regression tests plus native parity.
- [x] 1.3 Measure game allocations, output equivalence and throughput.
- [ ] 1.4 Document and verify repository gates.

## Evidence (2026-12-12)

MSVC cargo check --workspace and cargo test passed. Interpreter: 161 passed, one skipped; builtins: 99 passed. scripts/verify-aot.ps1: 10 parity checks passed. BlackEngine build/game-budget/da3d931a3e8a477ca54b8236b3ad10f8: matching game traces for 1,800 frames; operator new calls down 86.88% (2D), 44.90% (3D). See docs/aot.md.

Do not mark 1.4 complete: full native suite reported 101 passed with 10 unsupported files. External library checks stopped at missing wang-orm and incompatible wang-redis API respectively (build/frame-test-libraries.log and build/frame-aot-libraries.log).
