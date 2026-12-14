## Why

The existing 10,000-frame particle replay emits interpolated text every frame. It checks deterministic results, but cannot isolate steady-state allocator activity or frame-tail intervals. The VM’s checked monotonic microsecond clock is not available in the default Windows PE backend.

## What Changes

- Implement the existing checked `Time.NowUs()` on default self-linked Windows x64 MSVC, with no change to wall time or timers.
- Add a separate, opt-in Windows workload that compares quiet SoA arena counters and reports raw timed work and clock overhead independently.

## Capabilities

- New: `monotonic-clock`, the existing VM clock’s supported default Win64 native boundary.
- No new public function, ABI, stable gate rounds, runtime measurement mode, or latency thresholds.

## Impact

Cranelift call dispatch and the private freestanding runtime asset; optional Wang benchmark, evidence script, and documentation. Hosted Windows AOT and other AOT targets remain unsupported for this clock. The deterministic replay and its golden are unchanged.
