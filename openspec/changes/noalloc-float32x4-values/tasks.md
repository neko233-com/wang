## 1. Proof

- [x] Admit already-proven by-value float32x4 operations for NoAlloc only.
- [x] Preserve rejection of transitive SIMD byte reads/writes and the separate Deterministic boundary.

## 2. NEKO233 Windows x64

- [x] On exact `f93dbab`, the annotated integrator failed check/build with `E_EFFECT_UNPROVEN`. The unannotated source/PE both verified the expected lane after 8 ticks. Source VM analysis reported `live_slots=0` (one sample, not a total), and existing PE memstats reported `alloc_n=0`; the class allocation control reported `alloc_n=2`.
- [x] `cargo test --locked --offline -p wang-core --test effect_contracts` passed 12 tests. `cargo test --locked --offline -p wang-cli --test noalloc_float32x4` passed the annotated source VM, built/loaded archive VM, actual default standalone PE and its real allocating calibration. The annotated workload produced zero Wang arena allocation events.
- [x] Wang formatting, strict change/current effect OpenSpec checks and staged diff check passed.

Rebuilt baseline Windows COFF with the existing tool. No all-process heap, Rust bookkeeping, latency, full-gate or cross-platform claims.
