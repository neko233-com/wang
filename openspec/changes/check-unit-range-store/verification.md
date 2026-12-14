## Directed checks

Run `pwsh -NoProfile -File ./openspec/changes/check-unit-range-store/verify-source.ps1`. With the isolated compiler enabled, run `cargo test --offline --locked -j2 -p wang-core --lib --test checked_unit_await -- unit_range_`. The same source with the flag unset must not become an inline call.

Both original conversions have three lexical projection pairs. The counter is slot 0, the initial bool is slot 1. Both use target slots 0,1,2. PC2 is the only writer. The backedge preserves its incoming mask and the exit retires bit 0.

- Byte: targets 0x470024; Range at 4, break at 7; stores at 4,5,6,8. PC2 incoming 15, writeback 8, exit 14. Bit 2 is the only retained spill. With initial 250 the first prefix yields 254, 0, 0, then suffix 4. The second successful Break publishes 10, not 4 or 14. Division failure in the second iteration must not publish either intermediate 8 or 10 over the committed 4. The pending final target remains independent.
- Signed: targets 0x370024; Range at 5, Break at 5; store at 3. PC2 incoming 7, writeback 4, exit 6. The counter is distinct from the scalar. Verify 0 → 1 → 3, no fourth capture and no owner release for the signed sum.

## Integration oracles

Use separate, deadline-bounded owned invocations for source, cold and PE. The byte output lines are 0/4/1/10, 0/4/1/14/2/24/3/34/34, 0/4, then `accumulator clean`. Expect one stderr line `wang: task panic: division by zero`. Recheck owner baselines on all three passes.

Do not run the signed worker without an external controller. Use a fresh working directory, wait for `loop baseline`, signal `loop-release-first`, wait for `loop target pending`, signal `loop-release-step`, wait for 0/10/1, and only then signal `loop-release-final`. Expect `loop converged` with no stderr. Bound each transition, release gates on recovery, reap only owned processes in a finally path and verify no residual worker.

## Foshan Windows localized receipt

Exact D5b tested source 00108e056f95d6c35e4529a5c409c22c245c6637 on D5a, local rebuilt runtime F33345DA0759014DE4DC17D770B3591D4C47B874FE9FD0CA60DAFAAC042CEB91, typed CLI 5F1D9DC9E2DFACE65D03CE1685D76D4EABA74E34C3FBCE976366059299341190. Both old readonly and new writable checker groups (12 tests), the private VM writeback group (11 real schedules and a separate single-step rollback observation), and both counted Win64 lowering cases passed. Independent bounded C probe exercised 14 schedules and 15 refused registrations. Actual two original fixture conversions matched stdout, ordered faults and ownership controls under source VM, source-absent cold and self-linked PE. The real worker gate had Win64 OS threads 4,3,2 and VM/cold 20,20,20. Archive SHA-256 C41EB93518293A8503A348780BFE6E94AF4DE2D4D883126A324ABA4116B0FDB5 accumulator and 1658A29F5B94B4F77F26E6EBE6563B921461B1BD44F36B91BD89C8C8B0EB32C5 loop_workers. Earlier D5a ABI3 refused reproof before install; public W24 disabled ABI2 refused at the header. No owned process remained. This does not assert a same-source disabled rebuild, multiple writable variables, formatting parity outside these fixtures or a public feature switch.
