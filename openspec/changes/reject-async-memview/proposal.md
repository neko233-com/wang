## Why

A raw byte view aliases a backing buffer. A synchronous scope can keep the
borrow local, but a direct async expression or parameter has no lifetime
proof covering a possible suspension.

## What Changes

- **BREAKING**: reject directly typed raw views in async signatures and bodies.
- Keep synchronous helpers, copied slices and scalar async code available.
- Diagnose the declared type or the expression before contextual conversion.

## Capabilities

### Modified Capabilities

- `language-core`: direct raw view boundary in async functions and methods.

## Impact

Checker, documentation and focused tests. No VM, native runtime, archive
layout, public handle or compiler switch change.
