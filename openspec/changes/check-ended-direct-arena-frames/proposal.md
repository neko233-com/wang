## Why

An explicitly ended local arena and directly allocated slots could pass ordinary and optional ownership checking, then hit the backend's existing defensive runtime guard. The compiler already has a common checked ownership-flow pass and can diagnose this direct lifetime violation there.

## What Changes

- Track directly declared local arena owners and slot bindings through the existing mandatory flow.
- Reject a checked Get or Alloc when that binding belongs to a recognized frame that may already be ended.

## Capabilities

### Modified Capabilities

- `ownership-memory`: diagnose directly known ended-frame use before VM or native execution.

## Impact

The private mandatory flow and diagnostics, plus docs and scoped tests. No dynamic alias/escaping-handle proof, syntax, scheduler, C runtime or backend lifetime changes.
