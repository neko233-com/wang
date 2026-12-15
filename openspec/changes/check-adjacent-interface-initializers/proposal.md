## Why

A mutable global can be rebound before an interface call. Using its initial
class would select the wrong method; ignoring a proven last assignment can
miss a required global read. Adjacency is not enough after a possible worker
launch or host callback.

## What Changes

- Recognize one closed cold-start path and follow the checked class written
  immediately before dispatch.
- Keep the existing readiness order, diagnostics and ordinary dynamic calls.

## Capabilities

### Modified Capabilities

- `language-core`: global readiness at one proven mutable interface dispatch.

## Impact

A newly diagnosed forward read can be fixed by moving the required global
earlier or deferring the call until entry. No syntax, IR, runtime, ABI or
archive change.
