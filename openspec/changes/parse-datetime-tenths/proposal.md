## Why

The pattern formatter emits `9` for a 900 ms fraction at precision `S`.
Reading the same text as 9 ms advances the recorded event by 891 ms.
The old scan can also consume a following literal digit. This is a
precision issue in an existing PLAN E02 consumer, not a new clock.

## What Changes

- Fix only the single unquoted `S` input branch in the Wang datetime module.
- **BREAKING**: callers treating `S` as a variable-width count of milliseconds
  must pad that field to three digits and use `SSS`. Decimal fractions with
  two digits require `SS`.
- Document the migration and cover fixed offsets, pre-epoch times, every
  tenth and literal adjacency using a finite, healthy consumer.

## Capabilities

### Modified Capabilities

- `stdlib-datetime`: define the precision and cursor behavior of `S` in pattern input.

## Impact

Only the datetime Wang module, its test and fixture, guide and focused
specifications change. No new API, parser syntax, ABI, C runtime, ISO
input, formatter, timezone, scheduler or calendar arithmetic changes.
