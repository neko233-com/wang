## Why

A class instance stores a project-local key. Moving its module can invalidate
that key, and another class can reuse the same key. Unlike migrating a bare
object, retaining an Rc cannot replace the object without losing identity.

## What Changes

- Require a paired declaration, unchanged physical key, immutable scalar
  layout and actual object proof for direct class handles.
- Match live weak observers to direct retained owners in this transaction,
  without promoting observers or depending on the order of migration.
- **BREAKING**: direct class handles outside the proven subset require a
  cold load or fresh slot, even when earlier versions accepted equal keys.

## Capabilities

### Modified Capabilities

- `hot-reload-modules`: direct retained Rc and Weak class payloads.

## Impact

Windows VM preparation and focused tests. No wire format, C ABI, checker,
native runtime, public syntax, plugin or module-pairing changes.
