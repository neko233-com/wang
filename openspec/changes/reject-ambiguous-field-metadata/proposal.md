## Why

A schema lookup must not pick a different class when import order changes. Two legal modules can each declare `Cell`, but the VM took the first matching metadata entry and the native projection suppressed later aliases before inspecting their fields. Neither a field name nor an empty annotation is type evidence.

## What Changes

- **BREAKING**: reject ambiguous short class selectors, including `type:` aliases, for the four read-only field queries. Use a unique schema declaration instead of relying on module order.
- Keep unknown targets empty, exact graph-local keys distinct and dynamic arguments ordered. Preserve the trim obligations of all declarations needed to detect an ambiguous selector.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `annotations-reflection`: field reads select one class declaration before inspecting the requested metadata.

## Impact

The checker, current VM and native metadata path change together. No new syntax, runtime symbol, persistent key, host ABI, archive version or class layout. No general change to kind, target annotations, constructors or receiver-based mutation.
