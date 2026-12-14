## Why

Checked counted workers can already park at the same PC on two authenticated captured Tasks, but induction parity cannot express even the common case of consecutive iterations waiting on the same Task before switching to a second pending Task.

## What Changes

- Derive a finite Task selection schedule from the checked signed induction predicate: bounded signed comparisons, Boolean logic, and remainder by a positive integer literal.
- Carry the proven selector mask in the existing private descriptor. The scheduler reads one bit for the current budget; it never executes the predicate or queues a second waiter.
- Preserve fixed and parity descriptors and reject malformed schedules, impure predicates, and aliased handles.

## Capabilities

### Modified Capabilities

- async-await: one checked non-parity schedule on the existing counted resume PC.

## Impact

VM, the shared checked plan, Windows native continuation runtime, its normalized COFF and focused evidence only. No syntax, frame slots, spawn signature, new readiness source, ordinary async, hot reload, or target-allowlist change.
