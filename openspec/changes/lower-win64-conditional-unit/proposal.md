## Why

A checked Unit condition must execute once and observe just its chosen Task. Reusing the sequential mask without authenticating the graph would confuse a three-step channel chain with an owning branch that later revisits its first Task.

## What Changes

- Authenticate two four-site Win64 Unit graphs and their distinct fourth slots.
- Reuse the checked Select, generated cleanup and existing scheduler; register no observer on the unselected arm.
- Test invalid transfers, cancellation and ownership with a bounded native probe.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `async-await`: private checked conditional Unit graph admission and dispatch on Win64.

## Impact

Guarded native compiler and freestanding runtime only. No language-visible launcher, additional descriptor bit, public ABI, scope race or default change.
