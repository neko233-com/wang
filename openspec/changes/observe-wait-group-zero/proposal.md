## Why

Windows x64 treated a wait group as a one-consumer event. A new group
could not report zero, observers competed for the last signal, and an
unobserved signal could outlive the work it represented. The VM instead
checks the current counter. Completion must be observable without
consuming it.

## What Changes

- Use a zero predicate for Windows wait groups, including non-blocking
  probes, full-width adjustments and bounded waits.
- Document explicitly when to reuse a group and how to publish through
  already-supported shared storage. Add one normal Wang consumer.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `stdlib-sync`: specify repeated zero observations and completion visibility.

## Impact

Only the internal Windows Sync implementation, its fixture and related
docs change. The four hook signatures, opcodes, VM and scheduling stay
unchanged. No new language syntax or library dependency.
