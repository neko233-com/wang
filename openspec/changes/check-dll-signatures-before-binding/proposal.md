## Why

The library-import interpreter checked argument register classes after resolving
the export, and treated any unrecognized result as an integer. The native
adapter refused unsupported results. A declaration must not depend on which
backend happens to reach it first.

## What Changes

- Validate every library-bound signature during checking and recheck the same
  rules before resolving a symbol or emitting a typed adapter.
- Separate the VM import capability from declaration validity. Unsupported VM
  call shapes now fail before binding instead of invoking a padded thunk.
- Keep the separate embedding callback protocol. A failed argument conversion
  is not a value to hand to a native callback.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `ffi-dllimport`: declaration, argument limits and result admission.
- `engine-runtime`: pre-dispatch rejection of unrepresentable callback inputs.

## Impact

Incompatible declarations can no longer remain in unused modules of a checked
program. VM imports using floats or multiple arguments now require an
appropriate native backend. No change to the embedded DLL layout, the archive format, raw pointer
operations, platform loading policy, or ordinary Wang calls.
