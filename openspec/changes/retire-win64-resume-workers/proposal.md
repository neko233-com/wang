## Why

On the freestanding Win64 AOT path, a resumable task can publish its logical terminal result before the Windows thread for that stage actually returns. A stage that reparks need not publish any task result at all. Neither event establishes that the original thread handle is ready to retire. Root shutdown must account for these physical tails separately.

## What Changes

- Record one physical lease for each accepted resumable worker, including workers whose continuation reparks.
- Retire a lease only after waiting for and closing its exact original thread handle. Keep ambiguous retirement charged and fail closed rather than reporting a clean root drain.
- Keep checked Join, cancellation, task results, supported target behavior, and public language/API surfaces unchanged.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `async-await`: define the internal lifetime of the freestanding Win64 resumable worker separately from the logical lifetime of the task.

## Impact

Only the existing freestanding Windows x64 native runtime and its focused proof fixtures. No new syntax, API, hosted or cross-platform behavior, offline mode, or public diagnostics contract.
