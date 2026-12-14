## Context

The first child may already be waiting on an independent target while the callback submits its second child. Channel occupancy is not evidence of a submission, ownership or caller identity.

## Decisions

1. Only a single bare entry call owns the private parameterless driver. Its fresh channels carry readiness, target release, sibling release and exactly two Task observations. Keep the shared prerequisite and Ready proofs; a generic no-argument helper gains no launch authority.
2. A scoped callback receives two Tasks, the independent sibling gate and the observer transport. Its two sends evaluate in order: first a direct Unit branch, then an ordinary linked sibling. Correlate each sender, receiver, operation and returned handle. Neither published observer owns a child. Do not infer the second phase from queue length.
3. The parent waits at PC1 on slot 0, forwards slot 1 to the leaf only on Ready, and keeps the child linked. The leaf waits once on that independent target. No spills or parent announcement. Both workers receive separate cleanup scans. A leaf panic marks the branch Failed, not Cancelled. The sibling remains live. Only after its independent release and drain does the scope publish failure.
4. Uncommitted publication differs from terminal failure. An admitted Failed Task remains a real observer. On a missing sender or abort, preserve a committed first observation, close only the certified missing handoff and still-held private gates, and wait for owned cleanup. Never invent a handle or normal Send(1), double-release a gate, or cancel a published sibling to make progress.
5. Reconstruct proofs from the checked program on cold load and match the private runtime. Keep the earlier isolated build and the unchanged original scope source as rollback controls.

## Non-goals

No C3 ancestor conversion, arbitrary branch graph, detached work, generalized multi-producer channel policy, cross-platform signoff, whole scope migration or broader error recovery.
