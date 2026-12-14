## Why

A nested direct start inside `children.Send(...)` must belong to the scoped worker rather than main. A generic function callback loses that proof. A failed parent dispatch or unpublished child can leave the only receiver waiting forever.

## What Changes

- Bind a private local task thunk to the checked launch, parent reference, exact Send, child start and handoff receipt.
- Authenticate one live parent when registering the Unit observer. Retain the scheduler's existing child ownership and cancellation paths.
- Reject failed dispatch before Receive. Close only the exclusive handoff if publication fails, revoking any unreported child.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `async-await`: Win64 private scoped Unit handoff.

## Impact

Gated native lowering and the coordinated self-linked runtime. No public API, new callback signature, independent scheduler, archive change or default activation. This does not generalize arbitrary Channel<Task> transport.
