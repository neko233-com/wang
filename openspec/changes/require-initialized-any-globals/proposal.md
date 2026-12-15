## Why

A top-level `any` binding can omit its value, or be read before its
initializer completes. The VM's internal empty slot and a native zero word
do not represent a checked initial value. In particular, an explicit
integer zero must not be confused with a missing initializer.

## What Changes

- **Source compatibility:** require an initializer for an `any` global,
  including an unused declaration or a cold start with no preserved state.
- Use the same required-global read analysis as other globals without a
  valid default. Do not infer extra calls from erased values.
- Preserve real zero values, empty collection defaults and existing dynamic
  absence results.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `language-core`: cold readiness of a global whose own type is `any`.

## Impact

Shared checker classification only. No new syntax, editor grammar, dynamic
conversion, load order, host/runtime ABI, archive layout or migration change.
Older sources and source archives must supply the initial value or move a
premature read after initialization.
