## Why

In `while (serve_one()) {}` each finite request runs in the condition.
The first statement checks the reload slot, but the empty body cannot
supply the next statement boundary. A checked replacement can otherwise
remain queued while successive complete requests still enter the old code.

## What Changes

- Treat a return to the checked empty-body while condition in restartable
  main as a publication boundary. Let the active condition finish first.
- Reuse normal cancellation ordering, preflight, policy, commit, rejection
  and entry restart. No extra attempt on first evaluation or false exit.
- Exercise finite healthy host handoffs, including queued library refusal
  and release of old checked programs.

## Capabilities

### Modified Capabilities

- `hot-reload-modules`: restartable VM entry boundaries.

## Impact

VM statement dispatch, in-memory tests and hot reload documentation only.
No added thread, hook, public API, native execution or archive change.
