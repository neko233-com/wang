## Why

A fixed-offset match only needs a minute, but adding the offset to an extreme
int64 millisecond can wrap before the calendar is evaluated. The former
`next_after` also built its five-year ceiling in milliseconds: from
9223372036854719999 an immediate representable event could be skipped.
This concerns PLAN E02 and the numeric boundary of existing P0 consumers.

## What Changes

- Change only Wang cron's private time arithmetic and the two schedule methods.
- Keep parsing, the Sunday alias, DOM/DOW rules, search horizon and panic API.
- Add four focused tests and one finite transcript of ordinary valid queries.

## Capabilities

### Modified Capabilities

- `stdlib-cron`: define the signed epoch and representable strict successor.

## Impact

The built-in source, direct tests, one fixture and the package guide change.
Rebuild the compiler and consumers to embed the corrected module. A rollback
to the former module requires the same rebuild and reinstates the range bug.
No ABI, compiler implementation, object, clock, scheduler or host API change.
