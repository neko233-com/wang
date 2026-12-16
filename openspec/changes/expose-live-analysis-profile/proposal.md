## Why

The online analysis commands can return a live stack, but their profile remains empty until VM completion even when the attached profiler has already recorded completed calls.

## What Changes

Live snapshots reuse the current VM's existing, run-owned profiler rows. The terminal report remains frozen, and neither the wire format nor per-call instrumentation changes.

## Capabilities

### Modified Capabilities

- `runtime-analysis`: expose completed samples during an active interpreted run.

## Impact

No new server, worker admission, sampling policy, or native instrumentation.
