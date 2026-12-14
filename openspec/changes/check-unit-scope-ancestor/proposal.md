## Why

A scoped task cannot wait for its own owner to finish: the owner drains that task first. The old boolean Join can return false immediately. A typed await cannot express this protocol error as a Ready, Cancelled or Failed delivery.

## What Changes

- Trace the actual owner handle through a private one-slot channel and the child capture before planning any typed suspension.
- Reject a proved ancestor await at the expression. Preserve one independent Ready and one explicit synchronous Join in the positive control.
- Require the current selected operand, not every Task stored in the frame, to pass the dynamic cycle guard.

## Capabilities

### Modified Capabilities

- `async-await`: distinguish a synchronous ancestor observation from an invalid typed suspension.

## Impact

Private Windows candidate only. No public launch operation, fourth outcome, archive layout, ordinary driver permission or default change. No general cycle or arbitrary graph admission.
