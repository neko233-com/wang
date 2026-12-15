## Why

The close gate for ordinary Win64 VM channel sends previously applied only
when the ready queue already had spare storage. A first send to an empty
channel can need backing growth even though it is ready. That transfer
should respect the same owning-root close boundary.

## What Changes

- For an authenticated ready blocking sender, check its own close signal,
  prepare one spare deque slot through ordinary growth, then acquire the
  existing close gate to enqueue without allocating.
- An owning close that wins before the push leaves logical contents
  unchanged. Backing prepared during a race may remain allocated without
  making the payload visible.
- Preserve the existing channel-closed error, growth rules, legacy call
  paths, other waits, and normal FIFO order.

## Capabilities

### Modified Capabilities

- `coroutines`: ready blocking sends that grow the backing deque.
