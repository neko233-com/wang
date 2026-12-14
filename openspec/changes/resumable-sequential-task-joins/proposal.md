## Why

The existing experiment can park twice but describes both sites in dedicated fields. This cannot grow into a checked sequential continuation.

## What Changes

- Use one bounded sequence of checked resume instructions instead of special first/second dispatch.
- Keep one frame/ticket with validated successor PC and initialized spill mask. Support up to eight top-level Task awaits, four launch captures and twelve initialized local slots.
- Preserve ordinary calls, launch forms and explicit unsupported-target errors.

## Capabilities

### Modified Capabilities

- `async-await`: bounded sequential Task joins.

## Impact

Shared checked plan, VM worker ownership and Cranelift/Win64 private resume ABI. No persisted format or new public launch API, structured task linkage, generalized liveness analysis, or blocking fallback.
