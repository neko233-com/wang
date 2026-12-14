## Why

A configuration date can silently become a different day or time. For example, `parse_iso("2023-02-29")` returns March 1, and 25:15:00 returns 01:15 on the original day. The parser also skips unrecognized text between the clock and an offset.

## What Changes

- Validate the full date, clock, fractional digits and signed offset before constructing a DateTime.
- **BREAKING**: malformed inputs no longer normalize or lose trailing text. Existing valid fixed-offset forms and millisecond truncation are retained.
- Do not change pattern parsing, public signatures, formatting, constructors, arithmetic, cron or the host runtime.

## Capabilities

### New Capabilities

- `stdlib-datetime`: specify admission to the existing Wang ISO parser.

### Modified Capabilities

None. No new package or external dependency.

## Impact

Own only `crates/wang-core/stdlib/datetime.wang`, the matching hand-written test file, `docs/datetime.md`, the focused spec and this change. Use `examples/stdlib_datetime_cron.wang` unchanged as a consumer.
