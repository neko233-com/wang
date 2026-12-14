# 2026-12-14 Windows x64 language checkpoint

Exact candidate: 9768bb310652ef0301456de88100cad70b645e78.
This is an observed local checkpoint, not a release or an assertion that all
foundation requirements have been completed.

- Stable gate: VM serial and parallel each passed 56,286 with four expected
  skips; self-linked Cranelift passed 56,286, zero unsupported; 203 files.
- Generated conformance: 51,968 per VM/native and serial/parallel combination.
- Strict OpenSpec: 165 validation items. The deterministic particle sample
  matched all 10,000 frames in both backends.
- Explicit take: standalone and imported CLI paths, ownership diagnostics,
  and actual native/VM traces. Scoped tasks: Panic, cancellation, cleanup,
  typed synchronous task join and checked numeric failure each verified in
  real executables. The explicit Win64 hosted linker path was tested separately
  and is not a fallback for the default PE.
- Fixed binary32 payload: 1,000,000 logical cells contain 4,000,000 payload
  bytes. Table descriptors and allocator overhead are separate.
- Windows player: one-shot and live same-process replacement, package-local
  host isolation, and ABI/target rejection.
- Not proven by this checkpoint: general exception or async lowering, native
  Linux musl portability, independently installed editor builds, or production
  host/device compatibility.
