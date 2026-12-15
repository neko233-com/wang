## Why

A blocked VM channel sender can wake to a newly available slot after its root has closed. In the older path that readiness can bypass the cancellation check. An empty receiver can also pass its cancellation check before taking the channel lock again. Either path can touch a channel still in use by another invocation.

## What Changes

- Order the final ready blocking dequeue and an already-backed blocking enqueue against close of the sender's or receiver's own ordinary worker domain.
- Keep a transfer that completed before close. If close wins, return the existing cancellation error without changing the queue or notifying other waiters on behalf of the canceled operation.
- Keep growing sends, nonblocking attempts, pair selection, channel closure, other backends and other entry kinds unchanged.

## Capabilities

### Modified Capabilities

- `coroutines`: blocking channel delivery at a failed fresh VM root's ownership boundary.
