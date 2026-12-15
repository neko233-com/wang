## Why

`datetime.format` writes full names, but the pattern parser reads four scalars for any long name. September becomes the unknown prefix Sept and silently selects January. A quoted separator of the wrong value also passes if its length matches. The [existing guide](../../../docs/datetime.md) promises these tokens in both directions.

## What changes

- Consume English month and weekday names at their real widths; validate the existing single-digit weekday label.
- Match literal text exactly, including embedded NUL, and reject leftover text.
- **Compatibility:** incorrect names, separators, unclosed quotes and suffixes no longer parse as valid values. Use the matching format or correct the source text.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `stdlib-datetime`: DT3 and DT4 for `parse` and `parse_at`. This is a text-consumer slice of P0 strings / E02, not calendar or Unicode feature completion.

## Impact

Only the built-in Wang source, scoped Wang tests and consumer fixture, guide and specification. No public API, dependency, ABI, runtime, cron or ISO change.
