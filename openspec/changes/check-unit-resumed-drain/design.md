## Context

The caller discards the scoped callback's handle. That callback discards its parent's handle, and the resumed parent drops the leaf's handle. The root must remain accountable for all three. Static edge IDs are not runtime authority.

## Decisions

1. The root creates three distinct capacity-one channels, joins a completed prerequisite and confirms the unrelated gated worker is parked. It submits the one private callback, receives a single announcement, prints and releases that worker. The complete protocol may interleave only literal trace lines. No other call, reference, alias or channel use can impersonate an owner.
2. The parent captures two Tasks and one Channel<int>. Its only wait is PC1 on slot 0 (target mask 0x30000); slot 1 feeds the nested start. The leaf captures just this Task (0x10000). Each wait goes to Stop with no spills. The unrelated one-capture eight-site route still requires twelve checked spills. Both cleanup scans inspect their complete bodies; the one child operation is not a synchronous call.
3. Only the exact Ready projection and live job may consume the nested permission. No reusable token, host invocation, fabricated terminal completion or synchronous fallback. Admission links the real child before TrySend(1); observing a channel value never transfers ownership. A registered terminal failed leaf still has a real handle. A missing sender is different: fail or wake the certified wait and release the private gate if already held. Never signal success to cover admission failure or close an unproved channel.
4. Reconstruct from checked resolutions and executable statements after cold loading. Pair the private runtime and compiler. Revert the isolated set as a unit if any gate fails; keep the previous default-off build and original scope fixture.

## Non-goals

No second publisher or sibling aggregation, ancestor cycle, branch graph, generalized root recovery, cross-platform signoff or replacement of the original scope control.
