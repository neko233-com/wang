## Pending focused Windows verification

Use one authenticated stock Windows x64 MSVC CLI built from the final
integrated source, with no async or profiler opt-in. The only observation
switch is `WANG_JOIN_STATS=1` on the two actual runs; it cannot enable a split.

1. Run `tests/fixtures/ordinary-join-fresh-cli.wang` from a fresh local scratch
   project. Use the same natural, non-watch public CLI entry as normal runs.
2. Build one compatible `--target server` ABI 2 archive from that fixture and
   run a checked copy in a separate isolated directory containing only that
   archive. Preserve ordinary decode and capability checks.
3. For each run require rc 0, exact stdout `ordinary join: true` plus LF, both
   streams naturally closed and no owned Windows Job members. Stderr must
   include exactly one `ordinary-join/1 linked=1 dispatch_returned=1
   suffix_terminal=1 complete=1` summary, beside the expected archive banner
   for the cold run. No benchmark, worker cap, affinity or pool override.

The peer's finite wait only opens an observation window. A run with a zero
or incomplete counter is not evidence of suspension and must not be forced
or replayed as if it passed. The receipt is about one linked observer and
its existing terminal result, not the lifetime of every worker thread,
pool scalability, watch mode, other task bodies, ABI 3, or native AOT.
