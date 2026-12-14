## Why

A correct idle continuation has no worker that can poll ancestor or token cancellation. Without joining the existing scope accounting, the parent's completion also cannot cover that child's cleanup and terminal status.

## What Changes

- Existing `Task.LaunchResumable` attaches to the current handled Task, like `Task.LaunchScoped`; top-level and detached callers still create roots.
- A scope or bound token cancellation claims affected dormant frames without waiting for their awaited targets. Ready/running frames observe the inherited request at their existing delivery boundaries.
- Reuse scoped terminal precedence and sibling policy. A typed join of a self/ancestor observes false without parking.

## Capabilities

### Modified Capabilities

- `async-await` and its existing Task-scope integration: continuation wake-up and structured terminal ownership.

## Impact

VM task/ready lifecycle, Win64 PE and hosted runtime registration, checked pure continuation child forks and the private selector's Task-capture mask. No second scheduler, task API, arbitrary wait-cycle detection or extra suspension forms.
