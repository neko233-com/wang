## Why

Task, cancellation token and channel values use the same VM storage class
as Wang objects. Sharing storage must not make them host classes or let
the C value API register them. Static checks alone miss values selected
from containers or erased to any.

## What Changes

- Keep the three existing reserved object keys in one place. Class display
  names and fields never confer a resource identity.
- Reject direct resource signatures and guard actual outbound values, child
  retention, iteration and host callbacks without invalidating the parent.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `engine-runtime`: distinguish runtime resources from public opaque values.

## Impact

No public type, C layout, tag, status, registry protocol or scheduler change.
Code depending on treating an internal resource as a class must instead
expose a Wang function returning an ordinary representable result.
