## Why

A native test could report a later panic instead of its original checked failure, execute later effects, or reach a machine trap that prevented subsequent tests in that file. The VM already stops the failed case.

## What Changes

- Activate each native test before per-case global initialization, keep the first diagnostic and bypass the body on setup failure.
- Propagate synchronous checked failures through generated callers and cleanup paths. Keep one native image per file and avoid polling in ordinary programs.
- Bound the Windows fixtures by an owned process job, verify their deadlines, and regenerate the existing x64 Windows freestanding object.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `testing-runner`: stop synchronous native cases on the first checked failure and continue the file.

## Impact

Wang AOT test lowering, hosted and freestanding C test helpers, the bundled Win64 runtime and focused test fixtures. No syntax, public host ABI, CLI flag or per-case subprocess change.
