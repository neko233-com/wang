## Clock

Keep the checked zero-argument `int64` signature and all existing capability and effect policy. Native VM's baseline is an Instant initialized on its first read. The default Win64 PE uses QPC and QPF, publishing one shared first-read epoch by atomic compare-exchange. A racing earlier sample is reread against the published origin. Kernel32 clock imports must be retained only on reachability. No startup allocation, app FFI, deadline routing, or wall clock change.

Convert elapsed ticks with integer quotient/remainder. Multiplication on the fast path is bounded, the rare wide remainder path uses binary multiply/divide, and results saturate before crossing int64 maximum. Broken platform readings fail explicitly, not by substitution with wall or coarse time.

## Observation

Use one seed/update/oracle module with 130 particles: 32 full SIMD groups plus a two-row tail. The allocation executable runs common setup and checks every row's exact final state, with no clock or I/O in any of its three modes. Compare 0-frame and 10,000-frame counters in the same PE, then require an intentional extra-allocation positive control. This is a finite differential for instrumented Wang arena events only.

The timing executable preallocates its buffers, warms 256 frames, and samples 10,000 steps between separate monotonic reads. Store each result after the timing interval; output all raw rows only after timed work and the oracle. Separately sample consecutive clock calls and report p50/p95/p99/max by nearest rank. Do not subtract overhead percentiles, assert a time threshold, or infer process/VM-wide allocation, pause cause, or general performance.
