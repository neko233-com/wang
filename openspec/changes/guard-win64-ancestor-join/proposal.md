## Why

The existing scope fixture captures its parent only for a synchronous Join. An unselected capture is not an await dependency. Conversely, a selected Unit dependency on the waiter or an ancestor cannot produce a valid terminal case.

## What Changes

- Authenticate a fresh single-use self handoff and the actual parent in the observer's second slot.
- Keep the ready operand as the only await. Lower the separate synchronous Join with its existing ancestor refusal.
- Reject a selected Unit cycle before queuing a waiter or starting a worker; release outside the heap lock.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `async-await`: scoped Win64 direct Unit observers distinguish an ancestor capture from an awaited ancestor.

## Impact

Opt-in Win64 compiler and freestanding scheduler only. No new launcher, public ABI or nominal case. No default enablement.
