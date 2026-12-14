## Why

An ended VM arena can keep a full frame's backing allocation until every handle to the descriptor disappears. A length-only test cannot detect that retention. Game tools with large per-frame scratch buffers need explicit End to release this storage even when a diagnostic or local alias is still live.

## What Changes

- Mark the frame dead, detach its slot vector, and drop that vector after releasing both borrows.
- Replace the hand-written vector benchmark with a test driving real VM methods, including 100,000 allocations and a live alias.
- Exercise slot stability and independent frame lifetimes in the existing Wang integer control. Keep normal output unchanged.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `ownership-memory`: define the retained-capacity boundary of VM End separately from R7's per-slot allocation goal.

## Impact

C01, foundation `memory`, explicit handles R7 only. No Wang API, data layout, native runtime, ABI, editor protocol or compiler change. A frame can release its backing store earlier. Externally owned payloads remain valid.
