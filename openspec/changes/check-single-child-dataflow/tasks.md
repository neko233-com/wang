## 1. Private checked source

- [x] 1.1 Preserve one independent source example with two scalar pre-launch bindings and a branch.
- [x] 1.2 Derive the checked launch ordinal, operand IDs and actual resume range.
- [x] 1.3 Rebuild the lexical proof on source and cached IR and check the ordinary failure closure.
- [x] 1.4 Add narrow static tests for zero-output consumers, scalar helpers, exact crossing spans, and stale plans.

## 2. Windows integration gates

- [ ] 2.1 Run checked_async_child on opt-in and default builds, including prior negatives.
- [ ] 2.2 Verify real scheduler and Win64 admission use the same checked prefix, start and projection.
- [ ] 2.3 Verify source, source-absent cold and newly linked PE agree on the valid example. Check prefix and producer failures independently, with no replay or lost parent failure.
- [ ] 2.4 Retain relevant Unit controls and confirm no new orphan processes. Keep activation and release separate.
