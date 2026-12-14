## Why

The existing scoped handoff ends at a direct child. A resumed worker that starts a nested continuation needs exactly one capability tied to its live Ready invocation, not a transferable handle or blanket permission to launch.

## What Changes

- Validate a checked single-branch nested start in the gated Win64 backend.
- Delegate one private announcement obligation from a synchronous scope worker to its resumed parent. Preserve the scheduler's real child, failure and cancellation edges.
- Guard the certified root receiver and external gate on failed registration or publication.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `async-await`: one-site Win64 nested drain, one Ready-only nested registration and a unique announcement.

## Impact

Private opt-in Windows MSVC only; no public ABI, second scheduler, default, archive or cross-platform changes. This is not sibling failure propagation, ancestor cycle projection or a general root error recovery policy.
