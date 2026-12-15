## Why

The default Win64 native compiler keeps all checked register backedges on the structured path. A single ordinary signed int64 exclusive range has compatible comparison, cancellation and latch points in the current VM and Win64 implementations. It is the next bounded shared execution slice, without treating the read-only CFG query as executable.

## Changes

- Consume one checked register range in an admitted synchronous Win64 helper.
- Keep the existing accepted-iteration cancellation edge, signed cursor, snapshotted limit, and checked continue/break routes.
- Verify the real native CLIF dispatch and run a finite healthy fixture through source, source-free archive and a self-linked PE.

## Outside scope

No new IR, checker or runtime policy. While conditions, nested ranges, calls within a range graph, recoverable arithmetic, returns from inside that range, native-test mode, plugins, experimental task frames and unsupported shapes keep their prior lowering. No archive, public ABI, runtime object or other-platform change.
