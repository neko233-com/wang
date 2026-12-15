## Why

The initializer checker knows the actual implementation of some fixed receivers but does not currently follow a synchronous helper's locally selected interface receiver. Both a local binding and all of its replacement values can be well typed while the selected method reads a later required global.

## What Changes

- Check the reachable nominal candidates of a tracked local during cold initialization, including conditional assignment and a possible zero-iteration path.
- **BREAKING**: an initializer that may reach an unready global through one of these local dispatches is rejected. Initialize the dependency first or move the call after initialization.
- Preserve normal dispatch, original value checking and all unsupported dynamic and external boundaries.

## Capabilities

### Modified Capabilities
- `language-core`: cold initialization with lexically chosen interface receivers.

## Impact

The shared checker and its local data-flow module, matching user and OpenSpec notes, and source/VM fixtures. No parser, AOT, VM, reflection, ABI or general nullability syntax change.
