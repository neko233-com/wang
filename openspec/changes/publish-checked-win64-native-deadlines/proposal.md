## Why

The checked finite Int32 deadline already has separate source and cold ABI2 routes. A native generation must have its own measured runtime and checked origin rather than inheriting an interpreter or test-only grant.

## What Changes

- Add an opt-in Win64 console generation path for one exact finite deadline under the existing fresh no-replacement publisher.
- Keep other build routes unchanged and verify the independently qualified alternate runtime and stack before writing output.
- Observe and retire the original timer, worker and task owner within separate monotonic budgets, without publishing a late result or inventing successful cleanup.
