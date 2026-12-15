## Why

Fixed `byte[]` and raw views share data. A larger allocation must not silently
invalidate a view or retarget a previous alias. A normal receive buffer can
instead grow while it is still local and unexposed, between synchronous windows.

## What Changes

- Add `let ok = Bytes.TryGrow(owner, length);` for a proven local `Bytes.New`
  allocation only. Check this even without optional ownership analysis.
- Preserve the owner handle, copy the binary prefix, zero the new tail and
  release the previous payload only after committing the replacement.
- Keep literals, method dispatch, fixed buffers, existing raw views and scoped
  window lifetimes unchanged. Do not introduce a general resize method.

## Capabilities

### Modified Capabilities

- `language-core`: checked growth of an unexposed byte allocation.

## Impact

Checker and mandatory local ownership proof, VM, native byte lowering and
Types input. No exported host entry point, archive field, layout, new heap
slot, growable raw view or post-reallocation generation lookup.
