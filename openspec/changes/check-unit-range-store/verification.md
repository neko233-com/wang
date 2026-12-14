## Directed checks

Run `pwsh -NoProfile -File ./openspec/changes/check-unit-range-store/verify-source.ps1`. With the isolated compiler enabled, run `cargo test --offline --locked -j2 -p wang-core --lib --test checked_unit_await -- unit_range_`. The same source with the flag unset must not become an inline call.

Both original conversions have three lexical projection pairs. The counter is slot 0, the initial bool is slot 1. Both use target slots 0,1,2. PC2 is the only writer. The backedge preserves its incoming mask and the exit retires bit 0.

- Byte: targets 0x470024; Range at 4, break at 7; stores at 4,5,6,8. PC2 incoming 15, writeback 8, exit 14. Bit 2 is the only retained spill. With initial 250 the first prefix yields 254, 0, 0, then suffix 4. The second successful Break publishes 10, not 4 or 14. Division failure in the second iteration must not publish either intermediate 8 or 10 over the committed 4. The pending final target remains independent.
- Signed: targets 0x370024; Range at 5, Break at 5; store at 3. PC2 incoming 7, writeback 4, exit 6. The counter is distinct from the scalar. Verify 0 → 1 → 3, no fourth capture and no owner release for the signed sum.

## Integration oracles

Use separate, deadline-bounded owned invocations for source, cold and PE. The byte output lines are 0/4/1/10, 0/4/1/14/2/24/3/34/34, 0/4, then `accumulator clean`. Expect one stderr line `wang: task panic: division by zero`. Recheck owner baselines on all three passes.

Do not run the signed worker without an external controller. Use a fresh working directory, wait for `loop baseline`, signal `loop-release-first`, wait for `loop target pending`, signal `loop-release-step`, wait for 0/10/1, and only then signal `loop-release-final`. Expect `loop converged` with no stderr. Bound each transition, release gates on recovery, reap only owned processes in a finally path and verify no residual worker.
