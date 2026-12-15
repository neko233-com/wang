## Why

A preserving VM replacement can share an arena frame with the still-installed
program. Restoring the previous global table cannot undo changes to that frame
or the escape of a mutable value from one of its slots.

## What Changes

- Record the exact identity of frames created by `Arena.Begin` in the current
  preserving initializer, using only weak references and no lasting authority.
- Refuse `Arena.Alloc`, `Arena.End`, and `ArenaRef.Get` on other frames before
  opening their storage. `Arena.Len` remains observational.
- Leave cold initialization, use after publication, and existing strong and weak
  value ownership unchanged.

## Capabilities

### Modified Capabilities

- `hot-reload-modules`: VM transaction ownership of arena access.

## Impact

The canonical VM arena methods only. No changes to ABI2 archives, the external
ABI, the native runtime, or other mutable resource rollback rules.
