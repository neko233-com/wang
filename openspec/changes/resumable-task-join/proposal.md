## Why

The ordinary checked Task await still parks its VM worker or native thread for a pending target. This change exercises a real continuation without changing old calls or pretending the rest of async is resumable.

## What Changes

- Add experimental `Task.LaunchResumable` for a named, bounded async worker with one checked initial Task join.
- Register dormant frames without scheduling a worker. Dispatch the checked continuation only after a terminal result wins against direct cancellation.
- Reject unsupported captures, continuation control flow, and targets explicitly.

## Capabilities

### Modified Capabilities

- `async-await`: an opt-in fixed Task-join continuation; existing sync forms remain.

## Impact

Checker and shared IR, interpreter scheduler, Cranelift resume emission, Win64 native runtimes and support verification. No grammar, archive format, or existing ABI changes.
