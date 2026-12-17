## Why

A one-file edit invalidates the verified whole native object. A closed,
unchanged function can avoid repeated backend machine-code generation even
though the program still needs a fresh check and link.

## What Changes

- Keep the existing opt-in Win64 native cache and exact whole-object key.
- On a whole-object miss, admit only verified fixed-frame Int64 fragments,
  bound to the current checked module and lowered function.
- Treat unavailable, incompatible, or malformed fragments as misses.
  Preserve ordinary diagnostics and current object/PE emission.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `foundation`: narrow opt-in native backend reuse after a fresh check.

## Impact

No new CLI option, ABI, package format, dependency, or language semantics.
Other build lanes, targets and ineligible functions retain their existing
compilation and link routes. This does not implement module-granular
checking or prove the production DPAPI route.
