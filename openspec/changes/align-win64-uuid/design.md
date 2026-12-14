## Context

`crates/wang-core/src/builtins.rs::uuid_string` already uses two VM random words and, for v7, a big-endian six-byte timestamp. The native branches in `crates/wang-aot/src/lib.rs` call `wang_uuid_new` and `wang_uuid_v7`. The old freestanding loop used neither time nor a changing source. This is a platform primitive, not library or game logic.

## Goals / Non-Goals

Preserve the 36-character string representation and match field meanings across the Windows VM and standalone PE. Do not change policy, string ownership, the VM random sequence, any other platform or named ID APIs. No global ordering, global uniqueness, security properties, concurrent stress or performance claims.

## Decisions

- In Win64 freestanding types only, use the system-directory loader convention of `plugin_windows.inc` and the system-preferred RNG call shape of `local_io_fs.inc`. Neither implementation is imported as a dependency. Request 16 stack bytes, with a single owned DLL reference per call. No cache or global mutable generator state. A successful load always has exactly one release attempt, including lookup and generation failures. Fail through `wang_fail` before allocating or publishing a string on any error.
- Use the existing `t_sys_now_ms` timestamp (Unix milliseconds, zero before the epoch). Write the low 48 bits most significant byte first, before the existing masks and formatting. The lower 74 random bits remain in v7; v4 has 122 random bits.
- Use the current six-source identity to check the Cargo CLI before launch. Check the generated image is a self-linked x64 PE with the expected loader, clock and randomness path before entering it. The same Wang source exercises both versions. Remove the source in the disposable fixture before running the copied ABI 2 package in its own directory. Use pre-entry jobs with 20-second deadlines.
- Parse each UUID with an independent integer oracle. Save per-mode byte counts and digests rather than comparing unpredictable values. Check samples for repeats and varying v7 tails. Bracket each invocation with independent wall and elapsed clocks; allow an endpoint reversal and Windows clock granularity. Neither fixed sleeps nor sort order are evidence of a timestamp.

## Risks / Trade-offs

Loading and releasing a system DLL per call may cost more than a pooled implementation but leaves no shared loader state or persistent reference. A bounded sample can detect a constant generator; it cannot prove entropy quality or absence of collisions. Fault injection for OS loader/provider failure is not part of the normal local gate. The VM and PE deliberately do not promise identical random bytes.

## Migration

Rebuild the Win64 types object, CLI and any affected executable. Already assigned identifiers are not rewritten. Rollback requires reverting the source and regenerating the corresponding object and CLI together.
