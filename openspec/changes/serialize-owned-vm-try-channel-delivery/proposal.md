## Why

An ordinary Windows VM worker's blocking channel operations already have a commit boundary against closing its owning root. A worker using `TrySend` or a nonblocking receive could reach a ready queue operation without crossing the same boundary. That lets two calls on the same channel follow different ownership rules.

## What Changes

- Order ready nonblocking sends and receives against the owning root's close using the existing ordinary VM delivery gate.
- Preserve immediate no-transfer outcomes: `TrySend` returns false, `TryReceive` and `TryRecv` return absence, and `ReceiveOr` returns its already evaluated fallback.
- Keep any transfer that committed first. Do not close or notify the channel on behalf of a denied operation.

## Scope

The rule is for an authenticated ordinary Windows x64 MSVC VM worker. The blocking rules remain unchanged. It adds no cancellation behavior to the default Win64 PE runtime, no new authority or waiter, and no change to Join, Select, hosts or other platforms. Native comparison is limited to healthy FIFO and fallback behavior.
