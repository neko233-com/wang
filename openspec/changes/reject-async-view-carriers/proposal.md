## Why

A raw view can be present in a typed collection or in the implicit receiver
of an async method. Looking only at the top-level type misses these values
even when the checker knows every relevant field.

## What Changes

- **BREAKING**: apply the existing async view rejection to statically
  visible carriers, including a class reached through a field cycle.
- Keep synchronous raw helpers, ordinary copies, and unrelated names valid.

## Capabilities

### Modified Capabilities

- `language-core`: async raw-view containment in resolved storage types.

## Impact

The core checker gains a per-check class index. No runtime, ABI, public
type, archive field or opt-in switch changes.
